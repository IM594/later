"""Where each agent keeps its conversations and how to read them. One class per agent; to support another, add a class and list it in AGENTS.

Folders and formats were checked against the sources of CC Switch and Magpie, both MIT licensed."""
import contextlib, datetime, functools, glob, json, math, os, re, shutil, sqlite3, subprocess, time

import system
from system import APPS, HOME, ROOT, find, real

SHELL = ROOT + '/shell.json'
COPIES = ROOT + '/copies'
RECENT = 21 * 86400
PROXIES = [name for low in ('http_proxy', 'https_proxy', 'all_proxy', 'no_proxy') for name in (low, low.upper())]
KEYS = ('ANTHROPIC_API_KEY', 'ANTHROPIC_AUTH_TOKEN', 'ANTHROPIC_BASE_URL', 'CLAUDE_CODE_OAUTH_TOKEN', 'OPENAI_API_KEY', 'OPENAI_BASE_URL')
chosen = {}


def read(path, default):
    try:
        with open(path) as f: return json.load(f)
    except FileNotFoundError: return default


def lines(path, start=0, end=math.inf):
    with open(path, 'rb') as f:
        f.seek(start)
        for line in f:
            start += len(line)
            if start > end: return
            try: yield json.loads(line.decode(errors='ignore'))
            except ValueError: continue


def text_of(content):
    if isinstance(content, str): return content
    return '\n'.join(b.get('text') or '' for b in content or [] if isinstance(b, dict) and b.get('type') in ('text', 'input_text', 'output_text'))


# Some agents put what they know about the project around the words.
def typed(text):
    asked = re.findall(r'<user_query>\s*(.*?)\s*</user_query>', text, re.S)
    return '\n'.join(asked) if asked else re.sub(r'^@[\w-]+:\S*$', '', text, flags=re.M)


def clock(milliseconds): return datetime.datetime.fromtimestamp(milliseconds / 1000, datetime.timezone.utc).strftime('%Y-%m-%dT%H:%M:%SZ') if milliseconds else ''


def database(path):
    # A WAL database whose owner has quit cannot be opened with mode=ro alone.
    mode = 'mode=ro' if os.path.exists(path + '-wal') else 'mode=ro&immutable=1'
    return contextlib.closing(sqlite3.connect(f'file:{path}?{mode}', uri=True, timeout=5))


@functools.lru_cache(None)
def shell_now(names):
    with contextlib.suppress(OSError, subprocess.SubprocessError): return {name: value for name, value in system.shell_said().items() if name in names}
    return {}


# Neither an app nor a scheduled job sees what the shell sets, so a login shell is asked once a day. Of keys only the names are kept.
def shell(again=False):
    known = read(SHELL, {})
    if not again and time.time() - known.get('at', 0) < 86400: return known.get('set', {})
    names = {'PATH', *PROXIES, *(name for agent in AGENTS for name in agent.variables)}
    try: said = system.shell_said()
    except (OSError, subprocess.SubprocessError): return known.get('set', {})
    found = {name: value for name, value in said.items() if name in names}
    if any(name in said for name in KEYS): found['KEYS'] = ' '.join(name for name in KEYS if name in said)
    os.makedirs(ROOT, mode=0o700, exist_ok=True)
    with open(os.open(SHELL + '.tmp', os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o600), 'w') as f: json.dump({'at': time.time(), 'set': found}, f)
    os.replace(SHELL + '.tmp', SHELL)
    return found


def setting(name):
    value = os.environ.get(name) or shell().get(name) or ''
    return system.slashed(os.path.expanduser(value)) if value.startswith('~') or os.path.isabs(value) else ''


class Agent:
    key = name = ''
    variables = ()
    patterns = ()
    identifier = r'([^/]+)\.jsonl$'
    resume = None

    def homes(self): return []

    # A folder that has moved is read at its old and its new place; what the user picked comes first.
    @functools.lru_cache(None)
    def roots(self):
        found = []
        own = self.homes()
        others = [other + folder[len(HOME):] for other in system.other_homes() for folder in own if folder.startswith(HOME + '/')]
        for folder in map(real, [*map(os.path.expanduser, chosen.get(self.key, [])), *own, *filter(os.path.isdir, others)]):
            if folder not in found: found.append(folder)
        return found

    def files(self):
        found = {}
        for root in self.roots():
            for pattern in self.patterns:
                for path in find(f'{glob.escape(root)}/{pattern}', recursive=True):
                    match = re.search(self.identifier, path)
                    if match and self.wanted(path) and (match[1] not in found or os.path.getmtime(path) > os.path.getmtime(found[match[1]])): found[match[1]] = path
        return found

    def wanted(self, path): return True
    def is_empty(self): return not self.files()
    def kept_in(self, folder): return [p for p in self.files().values() if p.startswith(folder + '/')]
    def places(self): return self.roots()
    # `keep` names the conversations something still waits on.
    def refresh(self, keep=()): pass
    # Yields (role, text, moment, folder); a role of None only names the folder.
    def said(self, path, entries): raise NotImplementedError
    # The name a conversation has in its own app, and the app it was opened in.
    def title(self, path): return '', ''


class Claude(Agent):
    key, name, variables, resume = 'claude', 'Claude Code', ('CLAUDE_CONFIG_DIR',), 'claude --resume {}'
    patterns = ('projects/*/*.jsonl',)
    def homes(self): return [*filter(None, [setting('CLAUDE_CONFIG_DIR')]), HOME + '/.claude', HOME + '/.config/claude']

    def said(self, path, entries):
        for e in entries:
            queued = e.get('attachment') if e.get('type') == 'attachment' else None
            if queued and queued.get('type') == 'queued_command' and queued.get('commandMode') == 'prompt': yield 'user', text_of(queued.get('prompt')), e.get('timestamp'), e.get('cwd')
            elif e.get('type') in ('user', 'assistant') and not e.get('isSidechain') and not e.get('isMeta'): yield e['type'], text_of((e.get('message') or {}).get('content')), e.get('timestamp'), e.get('cwd')

    def title(self, path):
        title = app = ''
        for e in lines(path):
            app = app or {'claude-desktop': 'Claude 桌面版', 'cli': '终端'}.get(e.get('entrypoint'), '')
            title = e.get('customTitle') or e.get('aiTitle') or title
        return title, app


class Codex(Agent):
    key, name, variables, resume = 'codex', 'Codex', ('CODEX_HOME',), 'codex resume {}'
    patterns, identifier = ('sessions/**/*.jsonl', 'archived_sessions/*.jsonl'), r'([0-9a-f]{8}-[0-9a-f-]{27})\.jsonl$'
    def homes(self): return [*filter(None, [setting('CODEX_HOME')]), HOME + '/.codex']

    def said(self, path, entries):
        for e in entries:
            body = e.get('payload') or {}
            if e.get('type') == 'session_meta': yield None, '', None, body.get('cwd')
            elif e.get('type') == 'response_item' and body.get('type') == 'message' and body.get('role') in ('user', 'assistant'): yield body['role'], text_of(body.get('content')), e.get('timestamp'), None

    def title(self, path):
        identifier, root = re.search(self.identifier, path)[1], next(r for r in self.roots() if path.startswith(r + '/'))
        index = root + '/session_index.jsonl'
        return next((e.get('thread_name') or '' for e in reversed(list(lines(index)) if os.path.exists(index) else []) if e.get('id') == identifier), ''), ''


class Antigravity(Agent):
    key, name, resume = 'antigravity', 'Antigravity', 'agy --conversation {}'
    patterns, identifier = ('brain/*/.system_generated/logs/transcript.jsonl',), r'/brain/([^/]+)/'
    def homes(self): return [HOME + '/.gemini/antigravity-cli']

    def said(self, path, entries):
        root, identifier = path.split('/brain/')[0], re.search(self.identifier, path)[1]
        with database(root + '/conversation_summaries.db') as db: row = db.execute('select workspace_uris from conversation_summaries where conversation_id = ?', (identifier,)).fetchone()
        yield None, '', None, (json.loads(row[0] or '[]') or [''])[0].replace('file://', '') if row else ''
        for e in entries:
            if e.get('type') == 'USER_INPUT':
                asked = re.search(r'<USER_REQUEST>(.*?)</USER_REQUEST>', e.get('content') or '', re.S)
                yield 'user', asked.group(1) if asked else e.get('content') or '', e.get('created_at'), None
            elif e.get('source') == 'MODEL' and e.get('type') == 'PLANNER_RESPONSE': yield 'assistant', e.get('content') or '', e.get('created_at'), None


class Pi(Agent):
    key, name, variables, resume = 'pi', 'Pi', ('PI_CODING_AGENT_DIR', 'PI_CODING_AGENT_SESSION_DIR'), 'pi --session {}'
    patterns, identifier = ('sessions/*/*.jsonl', '*/*.jsonl', '*.jsonl'), r'([0-9a-f]{8}-[0-9a-f-]{27})\.jsonl$'
    def homes(self): return [*filter(None, [setting('PI_CODING_AGENT_SESSION_DIR'), setting('PI_CODING_AGENT_DIR')]), HOME + '/.pi/agent']

    def said(self, path, entries):
        for e in entries:
            if e.get('type') == 'session': yield None, '', None, e.get('cwd')
            elif e.get('type') == 'message' and (e.get('message') or {}).get('role') in ('user', 'assistant'): yield e['message']['role'], text_of(e['message'].get('content')), e.get('timestamp'), None


class Kimi(Agent):
    key, name, variables, resume = 'kimi', 'Kimi Code', ('KIMI_CODE_HOME',), 'kimi --session {}'
    patterns, identifier = ('sessions/*/*/agents/main/wire.jsonl',), r'/([^/]+)/agents/main/wire\.jsonl$'
    def homes(self): return [*filter(None, [setting('KIMI_CODE_HOME')]), HOME + '/.kimi-code']
    def state(self, path): return read(path.split('/agents/main/')[0] + '/state.json', {})

    def said(self, path, entries):
        state, session = self.state(path), path.split('/agents/main/')[0]
        folder, index = state.get('cwd') or state.get('workDir'), session + '/../../../session_index.jsonl'
        if not folder and os.path.exists(index): folder = next((e.get('workDir') for e in lines(index) if e.get('sessionId') == os.path.basename(session)), '')
        yield None, '', None, folder
        for e in entries:
            event, message = e.get('event') or {}, e.get('message') or {}
            if e.get('type') in ('turn.prompt', 'turn.steer') and (e.get('origin') or {}).get('kind') == 'user': yield 'user', text_of(e.get('input')), clock(e.get('time')), None
            elif e.get('type') == 'context.append_loop_event' and event.get('type') == 'content.part': yield 'assistant', text_of([event.get('part')]), clock(e.get('time')), None
            # Only conversations brought over from the older kimi-cli have these without a time; elsewhere they repeat what was read above.
            elif e.get('type') == 'context.append_message' and not e.get('time') and message.get('role') in ('user', 'assistant'): yield message['role'], text_of(message.get('content')), None, None

    def title(self, path):
        state = self.state(path)
        return state.get('title') or state.get('customTitle') or '', ''


class Droid(Agent):
    key, name, variables, resume = 'droid', 'Droid', ('FACTORY_HOME_OVERRIDE',), 'droid --resume {}'
    patterns = ('sessions/*.jsonl', 'sessions/*/*.jsonl')
    typed = ('', 'web', 'desktop', 'cli_tui', 'cli_acp', 'sdk')
    def homes(self): return [*(folder + '/.factory' for folder in filter(None, [setting('FACTORY_HOME_OVERRIDE')])), HOME + '/.factory']

    def said(self, path, entries):
        for e in entries:
            message = e.get('message') or {}
            if e.get('type') == 'session_start':
                # A subagent's conversation belongs to the one that called it.
                if e.get('callingSessionId'): return
                yield None, '', None, e.get('lastCwd') or e.get('cwd') or self.place(path)
            elif e.get('type') == 'compaction_state': yield 'summary', e.get('summaryText'), e.get('timestamp'), None
            elif e.get('type') == 'message' and message.get('role') in ('user', 'assistant'):
                if message.get('visibility') == 'llm_only' or message.get('hiddenFromUserViews') or message.get('hookEventName') or message.get('isUserVisible') is False: continue
                role = message['role']
                if role == 'user' and ((message.get('sender') or {}).get('kind') or (message.get('userMessageSource') or '') not in self.typed): role = 'agent'
                yield role, re.sub(r'<(system-notification|remote-delegation-instructions|user-delegation-instructions|slack-thread|slack-image-manifest)>.*?</\1>', '', text_of(message.get('content')), flags=re.S), e.get('timestamp'), None

    # Older files name the folder only in what the first message says about the computer.
    def place(self, path):
        with open(path, errors='ignore') as f: found = re.search(r'% pwd\\n(/[^\\"]+)', f.read(200000))
        return found[1] if found else ''

    def title(self, path): return next((e.get('title') or '' for e in lines(path)), ''), ''


class Cursor(Agent):
    key, name, variables, resume = 'cursor', 'Cursor', ('CURSOR_DATA_DIR', 'CURSOR_CONFIG_DIR'), 'cursor-agent --resume {}'
    patterns = ('projects/*/agent-transcripts/*/*.jsonl', 'projects/*/agent-transcripts/*.jsonl')
    def homes(self): return [*filter(None, [setting('CURSOR_DATA_DIR')]), HOME + '/.cursor']

    # A subagent's transcript lies in the folder of the conversation it worked for.
    def wanted(self, path): return os.path.basename(os.path.dirname(path)) in ('agent-transcripts', os.path.basename(path)[:-6])

    def about(self, path):
        for root in [*filter(None, [setting('CURSOR_CONFIG_DIR')]), HOME + '/.cursor', *self.roots()]:
            for found in find(f'{glob.escape(root)}/chats/*/{glob.escape(os.path.basename(path)[:-6])}/meta.json'): return read(found, {})
        return {}

    def said(self, path, entries):
        yield None, '', None, self.about(path).get('cwd') or self.place(path)
        at = clock(os.path.getmtime(path) * 1000)
        for e in entries:
            text = text_of((e.get('message') or {}).get('content'))
            if e.get('role') == 'user':
                stamp = re.search(r'<timestamp>\w+, (\w+ \d+, \d+, \d+:\d+ [AP]M) \(UTC([+-]\d+)?(?::(\d+))?\)</timestamp>', text)
                if stamp:
                    ahead = datetime.timedelta(hours=int(stamp[2] or 0), minutes=int((stamp[2] or '+')[0] + (stamp[3] or '0')))
                    at = (datetime.datetime.strptime(stamp[1], '%b %d, %Y, %I:%M %p') - ahead).strftime('%Y-%m-%dT%H:%M:%SZ')
                asked = re.findall(r'<user_query>\s*(.*?)\s*</user_query>', text, re.S)
                yield 'user', '\n'.join(asked) if asked else re.sub(r'<timestamp>.*?</timestamp>', '', text), at, None
            elif e.get('role') == 'assistant': yield 'assistant', text, at, None

    # The folder's name is the path with every sign turned into a dash.
    def place(self, path):
        slug, folder = path.split('/projects/')[1].split('/')[0], '/'
        while slug:
            names = sorted((n for n in os.listdir(folder) if os.path.isdir(os.path.join(folder, n))), key=len, reverse=True) if os.access(folder, os.R_OK) else []
            step = next((n for n in names for flat in [re.sub(r'[^a-zA-Z0-9]+', '-', n).strip('-')] if flat and (slug == flat or slug.startswith(flat + '-'))), None)
            if not step: return ''
            folder, slug = os.path.join(folder, step), slug[len(re.sub(r'[^a-zA-Z0-9]+', '-', step).strip('-')) + 1:]
        return folder

    def title(self, path): return self.about(path).get('title') or '', ''


# Tencent's agents write one format, the messages of the OpenAI Agents SDK.
class WorkBuddy(Agent):
    key, name, variables = 'workbuddy', 'WorkBuddy', ('WORKBUDDY_CONFIG_DIR', 'WORKBUDDY_AI_CONFIG_DIR')
    patterns = ('projects/*/*.jsonl',)
    def homes(self): return [*filter(None, map(setting, self.variables)), HOME + '/.workbuddy', HOME + '/.workbuddy-ai']

    def said(self, path, entries):
        for e in entries:
            role = e.get('role') if e.get('type') == 'message' else None
            text = text_of(e.get('content')) if role in ('user', 'assistant') and not (e.get('providerData') or {}).get('isMeta') else ''
            yield role, typed(text) if role == 'user' else text, clock(e.get('timestamp')), e.get('cwd')

    def title(self, path):
        given = [(e.get('type') == 'custom-title', e.get('customTitle') or e.get('aiTitle')) for e in lines(path) if e.get('type') in ('custom-title', 'ai-title')]
        return next((title for is_own in (True, False) for own, title in reversed(given) if own == is_own and title), ''), ''


class CodeBuddy(WorkBuddy):
    key, name, variables, resume = 'codebuddy', 'CodeBuddy', ('CODEBUDDY_CONFIG_DIR',), 'codebuddy --resume {}'
    def homes(self): return [*filter(None, map(setting, self.variables)), HOME + '/.codebuddy']


class Copilot(Agent):
    key, name, variables, resume = 'copilot', 'Copilot', ('COPILOT_HOME',), 'copilot --resume={}'
    patterns, identifier = ('session-state/*/events.jsonl',), r'/session-state/([^/]+)/events\.jsonl$'
    def homes(self): return [*filter(None, [setting('COPILOT_HOME')]), HOME + '/.copilot']

    def said(self, path, entries):
        for e in entries:
            data = e.get('data') or {}
            if e.get('type') == 'session.start': yield None, '', None, (data.get('context') or {}).get('cwd')
            # What a subagent is told and what a skill adds is written down as if the user had said it.
            elif data.get('parentToolCallId') or data.get('parentAgentTaskId') or data.get('source') not in (None, 'user'): continue
            elif e.get('type') in ('user.message', 'assistant.message'): yield e['type'].split('.')[0], data.get('content'), e.get('timestamp'), None

    def title(self, path):
        about = path.replace('events.jsonl', 'workspace.yaml')
        if not os.path.exists(about): return '', ''
        with open(about) as f: found = re.search(r'^name: *(.+)$', f.read(), re.M)
        return found[1].strip(' \'"') if found else '', ''


# These write what Claude Code writes, each into a folder of its own.
class Qoder(Claude):
    key, name, variables, resume = 'qoder', 'Qoder', ('QODER_CONFIG_DIR',), 'qodercli --resume {}'
    def homes(self): return [*filter(None, [setting('QODER_CONFIG_DIR')]), HOME + '/.qoder']


class QoderCN(Claude):
    key, name, variables, resume = 'qoder-cn', 'Qoder CN', ('QODERCN_CONFIG_DIR',), 'qoderclicn --resume {}'
    def homes(self): return [*filter(None, [setting('QODERCN_CONFIG_DIR')]), HOME + '/.qoder-cn']


class IFlow(Claude):
    key, name, variables, resume = 'iflow', 'iFlow', (), None
    def homes(self): return [HOME + '/.iflow']


class Grok(Agent):
    key, name, variables, resume = 'grok', 'Grok Build', ('GROK_HOME',), 'grok --resume {}'
    patterns, identifier = ('sessions/*/*/updates.jsonl', 'archived_sessions/*/*/updates.jsonl'), r'/([^/]+)/updates\.jsonl$'
    def homes(self): return [*filter(None, [setting('GROK_HOME')]), HOME + '/.grok']
    def about(self, path): return read(path.replace('updates.jsonl', 'summary.json'), {})
    def wanted(self, path): return not str(self.about(path).get('session_kind') or '').startswith('subagent')

    # Every message comes in pieces.
    def said(self, path, entries):
        yield None, '', None, (self.about(path).get('info') or {}).get('cwd')
        role, text, at = None, '', ''
        for e in entries:
            update = (e.get('params') or {}).get('update') or {}
            about = update.get('_meta') or {}
            speaker = {'user_message_chunk': 'user', 'agent_message_chunk': 'assistant'}.get(update.get('sessionUpdate'))
            if any(about.get(mark) for mark in ('hidden', 'hostTurn', 'synthetic', 'isSynthetic', 'isMeta')): speaker = None
            if speaker != role:
                yield role, text, at, None
                role, text, at = speaker, '', clock((e.get('timestamp') or 0) * 1000)
            if speaker: text += text_of(update['content'] if isinstance(update.get('content'), list) else [update.get('content')])
        yield role, text, at, None

    def title(self, path): return self.about(path).get('generated_title') or self.about(path).get('session_summary') or '', ''


class Cline(Agent):
    key, name, variables, resume = 'cline', 'Cline', ('CLINE_SESSION_DATA_DIR', 'CLINE_DATA_DIR', 'CLINE_DIR'), 'cline --id {}'
    patterns, identifier = ('sessions/*/*.messages.json', '*/*.messages.json'), r'/([^/]+)\.messages\.json$'
    def homes(self): return [*filter(None, [setting('CLINE_SESSION_DATA_DIR'), setting('CLINE_DATA_DIR'), setting('CLINE_DIR') and setting('CLINE_DIR') + '/data']), HOME + '/.cline/data']
    # A subagent's messages lie in the folder of the conversation it worked for.
    def wanted(self, path): return os.path.basename(path) == os.path.basename(os.path.dirname(path)) + '.messages.json'
    def about(self, path): return read(path.replace('.messages.json', '.json'), {})

    def said(self, path, entries):
        yield None, '', None, self.about(path).get('cwd')
        for message in read(path, {}).get('messages') or []:
            about, text = message.get('metadata') or {}, text_of(message.get('content'))
            if about.get('displayOnly') or about.get('kind') or about.get('displayRole') in ('system', 'status', 'error') or about.get('userRunSpan') == 0 and '<user_input' not in text: continue
            asked = re.findall(r'<user_input[^>]*>(.*?)</user_input>', text, re.S) if message.get('role') == 'user' else []
            yield message.get('role'), '\n'.join(asked) or text, clock(message.get('ts')), None

    def title(self, path): return (self.about(path).get('metadata') or {}).get('title') or '', ''


# Both grew out of Pi and kept its format.
class OhMyPi(Pi):
    key, name, variables, resume = 'omp', 'Oh My Pi', (), 'omp --resume {}'
    patterns = ('agent/sessions/*/*.jsonl', 'profiles/*/agent/sessions/*/*.jsonl')
    def homes(self): return [HOME + '/.omp']


class StepCode(Pi):
    key, name, variables, resume = 'stepcode', 'Step Code', ('STEP_CODING_AGENT_SESSION_DIR', 'STEP_CODING_AGENT_DIR'), 'step --session {}'
    def homes(self): return [*filter(None, map(setting, self.variables)), HOME + '/.stepcode/agent']


# Kept in a database or packed, so the recent ones are copied out as plain lines, which an agent given a handoff can read too.
class Copied(Agent):
    patterns = ('*.jsonl',)
    def roots(self): return [f'{COPIES}/{self.key}']
    def places(self): return super().roots()
    def recent(self): raise NotImplementedError
    def copy(self, place): raise NotImplementedError

    def refresh(self, keep=()):
        folder, recent = self.roots()[0], self.recent()
        if not recent: return
        os.makedirs(folder, mode=0o700, exist_ok=True)
        for name in os.listdir(folder):
            path, identifier = f'{folder}/{name}', name[:-6]
            is_old = time.time() - os.path.getmtime(path) > RECENT
            # Gone from its own app, or too old for anything to come of it.
            if identifier not in recent and not (is_old and identifier in keep): os.remove(path)
        for identifier, (changed, place) in recent.items():
            path = f'{folder}/{identifier}.jsonl'
            if time.time() - changed > RECENT or os.path.exists(path) and abs(os.path.getmtime(path) - changed) < 0.01: continue
            with open(os.open(path + '.tmp', os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o600), 'w') as f:
                for entry in self.copy(place): f.write(HIDE(json.dumps(entry, ensure_ascii=False)) + '\n')
            os.utime(path + '.tmp', (changed, changed)); os.replace(path + '.tmp', path)

    def said(self, path, entries):
        for e in entries:
            if 'folder' in e: yield None, '', None, e['folder']
            else: yield e['role'], e['text'], e['at'], None

    def title(self, path): return next((e.get('title') or '' for e in lines(path)), ''), ''


class OpenCode(Copied):
    key, name, variables, resume = 'opencode', 'OpenCode', ('XDG_DATA_HOME', 'OPENCODE_DB'), 'opencode --session {}'
    def homes(self): return [*(folder + '/opencode' for folder in filter(None, [setting('XDG_DATA_HOME')])), HOME + '/.local/share/opencode']
    def is_empty(self): return not self.stores()
    def kept_in(self, folder): return [p for p in self.stores() if p.startswith(folder + '/')]
    def stores(self): return [p for p in dict.fromkeys([setting('OPENCODE_DB'), *(r + '/opencode.db' for r in self.places())]) if p and os.path.exists(p)]

    def recent(self):
        found = {}
        for store in self.stores():
            with database(store) as db:
                tables = {name for name, in db.execute("select name from sqlite_master where type = 'table'")}
                # Version 2 copies every conversation into tables of its own.
                for table in ('session', 'session_v2'):
                    if table not in tables: continue
                    for identifier, changed in db.execute(f"select id, time_updated from {table} where coalesce(parent_id, '') = '' and time_updated > ?", ((time.time() - RECENT) * 1000,)): found[identifier] = (changed / 1000, (store, table, identifier))
        return found

    def copy(self, place):
        store, table, identifier = place
        with database(store) as db:
            folder, title = db.execute(f"select directory, coalesce(title, '') from {table} where id = ?", (identifier,)).fetchone()
            yield {'folder': folder, 'title': title}
            if table == 'session_v2':
                for kind, data, at in db.execute("select type, data, time_created from session_message where session_id = ? and type in ('user', 'assistant') order by seq", (identifier,)):
                    data = json.loads(data)
                    yield {'role': kind, 'text': data.get('text') or '' if kind == 'user' else text_of(data.get('content')), 'at': clock(at)}
                return
            for message, data, at in db.execute('select id, data, time_created from message where session_id = ? order by time_created, id', (identifier,)).fetchall():
                parts = [json.loads(p) for p, in db.execute('select data from part where message_id = ? order by id', (message,))]
                yield {'role': json.loads(data).get('role'), 'text': text_of([p for p in parts if not p.get('synthetic') and not p.get('ignored')]), 'at': clock(at)}


class DeepSeek(Copied):
    key, name, variables = 'dsh', 'DeepSeek Harness', ('DSH_HOME', 'DSH_DESKTOP_NEXT_HOME')
    unpack = 'const z=require("zlib"),f=require("fs");let b=f.readFileSync(process.argv[1]);while(b.length){let r;try{r=z.zstdDecompressSync(b,{info:true})}catch{break}process.stdout.write(r.buffer);if(!r.engine.bytesWritten)break;b=b.subarray(r.engine.bytesWritten)}'

    def homes(self):
        apps = APPS + '/'
        moved = [read(apps + 'DSH NEXT/home/desktop-next-location.json', {}).get('home'), read(apps + 'DSH Desktop/data-directory/state.json', {}).get('activeHome')]
        return [*filter(None, [setting('DSH_HOME'), *moved, setting('DSH_DESKTOP_NEXT_HOME')]), HOME + '/.dsh']

    def is_empty(self): return not self.recent()
    def kept_in(self, folder): return [p for _, p in self.recent().values() if p.startswith(folder + '/')]

    def recent(self):
        found = {}
        for root in self.places():
            for folder in find(glob.escape(root) + '/sessions/*/*/'):
                files = [(int(m[1] or 0), os.path.getmtime(folder + n), folder + n) for n in os.listdir(folder) for m in [re.match(r'session(?:\.v(\d+))?\.jsonl(\.zstd)?$', n)] if m]
                identifier = os.path.basename(folder.rstrip('/'))
                # The file of an older format stays behind when a conversation is carried over.
                if files and (identifier not in found or max(files)[1] > found[identifier][0]): found[identifier] = max(files)[1:]
        return found

    def entries(self, path):
        if not path.endswith('.zstd'): return list(lines(path))
        command = ['zstd', '-dcq', path] if shutil.which('zstd') else ['node', '-e', self.unpack, path]
        if not shutil.which(command[0]): raise RuntimeError('later: DeepSeek Harness conversations need zstd or node to be read')
        # The last batch may still be being written; what came before it counts.
        said, entries = subprocess.run(command, capture_output=True, timeout=60).stdout.decode(errors='ignore'), []
        for line in said.splitlines():
            with contextlib.suppress(ValueError): entries.append(json.loads(line))
        if not entries: raise RuntimeError('later: a DeepSeek Harness conversation could not be unpacked')
        return entries

    def copy(self, place):
        entries = self.entries(place)
        head = entries[0]
        if head.get('parentSession') or head.get('delegationDepth'): return
        titles = [e['data'].get('title') for e in entries if e.get('type') == 'session/title']
        yield {'folder': head.get('cwd') or '', 'title': titles[-1] if titles else ''}
        for e in entries:
            data, replaces = e.get('data') or {}, isinstance(e.get('surfaceOp'), dict) and e['surfaceOp'].get('op') == 'replace'
            if replaces: continue
            source = data.get('source') or {}
            if e.get('type') == 'user/message':
                role = 'user' if source.get('kind') == 'user' else 'agent' if source.get('form') == 'relay' or source.get('kind') in ('agent-message', 'team-message') else None
                if role: yield {'role': role, 'text': text_of(data.get('content')), 'at': clock(e.get('time'))}
            elif e.get('type') == 'assistant/message': yield {'role': 'assistant', 'text': text_of((data.get('message') or {}).get('content')), 'at': clock(e.get('time'))}


class ZCode(Copied):
    key, name = 'zcode', 'ZCode'
    def homes(self): return [HOME + '/.zcode']
    def is_empty(self): return not self.stores()
    def kept_in(self, folder): return [p for p in self.stores() if p.startswith(folder + '/')]
    def stores(self): return [p for p in (r + '/cli/db/db.sqlite' for r in self.places()) if os.path.exists(p)]

    def recent(self):
        found = {}
        for store in self.stores():
            with database(store) as db:
                # Older versions delete a conversation for good and have no mark for it.
                is_kept = 'time_deleted is null and ' if any(column[1] == 'time_deleted' for column in db.execute('pragma table_info(session)')) else ''
                for identifier, changed in db.execute(f"select id, time_updated from session where {is_kept}(parent_id is null and task_type = 'interactive' or task_type in ('fork', 'workflow_parent')) and time_updated > ?", ((time.time() - RECENT) * 1000,)): found[identifier] = (changed / 1000, (store, identifier))
        return found

    # The app gives a conversation its name in an index of its own.
    def named(self, store, identifier):
        index = store.split('/cli/')[0] + '/v2/tasks-index.sqlite'
        if not os.path.exists(index): return ''
        with contextlib.suppress(sqlite3.Error), database(index) as db: return (db.execute('select title from tasks where task_id = ? and deleted = 0', (identifier,)).fetchone() or [''])[0]
        return ''

    def copy(self, place):
        store, identifier = place
        with database(store) as db:
            folder, title = db.execute("select directory, coalesce(title, '') from session where id = ?", (identifier,)).fetchone()
            yield {'folder': folder, 'title': self.named(store, identifier) or title}
            for message, data in db.execute('select id, data from message where session_id = ? order by sequence', (identifier,)).fetchall():
                data = json.loads(data)
                # Reminders and notices the app sends to the model stand under the user's role too.
                if (data.get('semantics') or {}).get('kind', 'user_prompt') not in ('user_prompt', 'assistant_response'): continue
                parts = [json.loads(p) for p, in db.execute('select data from part where message_id = ? order by sequence', (message,))]
                yield {'role': data.get('role'), 'text': text_of([p for p in parts if not p.get('synthetic') and not p.get('ignored')]), 'at': clock((data.get('time') or {}).get('created'))}


class MiniMax(Copied):
    key, name, variables, resume = 'mcode', 'MiniMax Code', ('MINIMAX_DATA_DIR', 'MAVIS_DATA_DIR'), 'mcode --session {}'
    def homes(self): return [*filter(None, map(setting, self.variables)), HOME + '/.minimax']
    def is_empty(self): return not self.stores()
    def kept_in(self, folder): return [p for p in self.stores() if p.startswith(folder + '/')]
    def stores(self): return [p for p in (r + '/v2/sqlite/runtime-state.sqlite' for r in self.places()) if os.path.exists(p)]

    def recent(self):
        found = {}
        for store in self.stores():
            with database(store) as db:
                for identifier, changed in db.execute("select session_id, updated_at_ms from local_runtime_sessions where visibility <> 'hidden' and archived = 0 and parent_session_id is null and session_kind not in ('peek', 'channel', 'cron') and updated_at_ms > ?", ((time.time() - RECENT) * 1000,)): found[identifier] = (changed / 1000, (store, identifier))
        return found

    def copy(self, place):
        store, identifier = place
        with database(store) as db:
            folder, title = db.execute("select workspace_dir, coalesce(title, '') from local_runtime_sessions where session_id = ?", (identifier,)).fetchone()
            yield {'folder': folder, 'title': title}
            if db.execute('select 1 from local_runtime_message_row_migrations where session_id = ?', (identifier,)).fetchone(): rows = db.execute('select data_json, created_at_ms from local_runtime_message_rows where session_id = ? order by id', (identifier,)).fetchall()
            else: rows = [(json.dumps(m), None) for said, in db.execute('select display_messages_json from local_runtime_messages where session_id = ?', (identifier,)) for m in json.loads(said)]
            for data, at in rows:
                data = json.loads(data)
                if data.get('role') in ('user', 'assistant'): yield {'role': data['role'], 'text': text_of(data.get('msg_content')), 'at': clock(at or float(data.get('timestamp') or data.get('created_at') or 0))}


# The editor keeps every message in a file of its own.
class CodeBuddyEditor(Copied):
    key, name = 'codebuddy-ide', 'CodeBuddy 编辑器'
    def homes(self): return [APPS + '/CodeBuddyExtension/Data']
    def is_empty(self): return not self.found()
    def kept_in(self, folder): return [p for p in self.found().values() if p.startswith(folder + '/')]
    def found(self): return {os.path.basename(os.path.dirname(p)): p for r in self.places() for p in find(glob.escape(r) + '/*/CodeBuddyIDE/*/history/*/*/index.json') if os.path.isdir(os.path.dirname(p) + '/messages')}
    def recent(self): return {identifier: (os.path.getmtime(p), p) for identifier, p in self.found().items()}

    def copy(self, place):
        folder, said, where = os.path.dirname(place), [], ''
        for entry in read(place, {}).get('messages') or []:
            message = read(f"{folder}/messages/{entry['id']}.json", None)
            if not message or message.get('role') not in ('user', 'assistant'): continue
            text = text_of(json.loads(message['message']).get('content'))
            if message['role'] == 'user': where, text = where or next(iter(re.findall(r'^Workspace Folder: *(\S.*?) *$', text, re.M)), ''), typed(text)
            said.append({'role': message['role'], 'text': text, 'at': (message.get('createdAt') or '')[:19] + 'Z'})
        listed = read(os.path.dirname(folder) + '/index.json', {}).get('conversations') or []
        yield {'folder': where, 'title': next((c.get('name') or '' for c in listed if c.get('id') == os.path.basename(folder)), '')}
        yield from said


# A message is written again when it changes, and going back is one more line.
class Gemini(Copied):
    key, name, variables, resume = 'gemini', 'Gemini CLI', ('GEMINI_CLI_HOME',), 'gemini --resume {}'
    def homes(self): return [*(folder + '/.gemini' for folder in filter(None, [setting('GEMINI_CLI_HOME')])), HOME + '/.gemini']
    def is_empty(self): return not self.recent()
    def kept_in(self, folder): return [p for _, p in self.recent().values() if p.startswith(folder + '/')]

    def recent(self):
        found = {}
        for path in sorted(p for r in self.places() for p in find(glob.escape(r) + '/tmp/*/chats/*.json*')):
            head = next(lines(path), {}) if path.endswith('.jsonl') else read(path, {})
            if head.get('sessionId') and head.get('kind') != 'subagent': found[head['sessionId']] = (os.path.getmtime(path), path)
        return found

    def copy(self, place):
        about, said = {}, {}
        for e in lines(place) if place.endswith('.jsonl') else [read(place, {})]:
            fresh = e.get('$set') or e
            if '$rewindTo' in e:
                names = list(said)
                for name in names[names.index(e['$rewindTo']) if e['$rewindTo'] in said else 0:]: del said[name]
            elif isinstance(e.get('id'), str): said[e['id']] = e
            else:
                if '$set' in e and 'messages' in fresh: said = {}
                about.update(fresh); said.update((m['id'], m) for m in fresh.get('messages') or [] if m.get('id'))
        where = os.path.dirname(os.path.dirname(place)) + '/.project_root'
        with open(where) if os.path.exists(where) else contextlib.nullcontext() as f: yield {'folder': f.read().strip() if f else '', 'title': about.get('summary') or ''}
        for m in said.values():
            text = m.get('content') if isinstance(m.get('content'), str) else '\n'.join(p.get('text') or '' for p in m.get('content') or [] if isinstance(p, dict))
            if m.get('type') in ('user', 'gemini') and not re.match(r'\s*<(session|hook)_context>', text): yield {'role': 'user' if m['type'] == 'user' else 'assistant', 'text': text, 'at': m.get('timestamp') or ''}


class Doubao(Agent):
    key, name, resume = 'doubao', '豆包', 'doubao --resume {}'
    patterns, identifier = ('*.json',), r'(\d+)\.json$'
    def roots(self): return [ROOT + '/doubao']

    def said(self, path, entries):
        for turn in read(path, []):
            yield 'user', turn.get('query') or '', None, None
            yield 'assistant', turn.get('response') or '', None, None


HIDE = lambda text: text
AGENTS = [Claude(), Codex(), Cursor(), OpenCode(), Antigravity(), Kimi(), DeepSeek(), Droid(), Pi(), Copilot(), Gemini(), WorkBuddy(), CodeBuddy(), CodeBuddyEditor(), ZCode(), Qoder(), QoderCN(), IFlow(), Grok(), Cline(), MiniMax(), OhMyPi(), StepCode(), Doubao()]
BY_KEY = {agent.key: agent for agent in AGENTS}
NAMES = {agent.key: agent.name for agent in AGENTS}
about = lambda source, identifier: {}


# Asks the shell once more where things are; for when an agent's conversations are no longer where they were.
def look_again():
    shell(again=True)
    Agent.roots.cache_clear()


def owner(path): return next(agent for agent in AGENTS if any(path.startswith(root + '/') for root in agent.roots()))


# An agent that only this computer has can be added in a file of the user's own beside the data; docs/reference.md says how.
OWN = ROOT + '/own.py'
if os.path.exists(OWN):
    with open(OWN) as own: exec(compile(own.read(), OWN, 'exec'))
