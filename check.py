#!/usr/bin/python3 -I
# How a time in a sentence is pinned down when it is written and put into words when it is read, and how conversations are found and read. Run by ./check.sh.
import contextlib, datetime, functools, importlib.machinery, importlib.util, json, os, sys, tempfile, time
# The samples speak of days as they fall there.
os.environ['TZ'] = 'Asia/Shanghai'
if hasattr(time, 'tzset'): time.tzset()
sys.dont_write_bytecode = True
# Windows keeps a file that somebody still has open.
room = functools.partial(tempfile.TemporaryDirectory, **({'ignore_cleanup_errors': True} if os.name == 'nt' else {}))
loader = importlib.machinery.SourceFileLoader('later', os.path.join(os.path.dirname(os.path.abspath(__file__)), 'later'))
later = importlib.util.module_from_spec(importlib.util.spec_from_loader('later', loader)); loader.exec_module(later)

with room() as folder:
    path, cache = os.path.join(folder, 'one.jsonl'), os.path.join(folder, 'cache.db')
    owner, later.agents.owner = later.agents.owner, lambda path: later.agents.BY_KEY['claude']
    line = lambda text, role='user': json.dumps({'type': role, 'message': {'content': text}, 'timestamp': '2026-12-29T01:00:00Z', 'cwd': '/work'}) + '\n'
    unread = []
    def said(want, change, mode='a', fresh=False):
        with open(path, mode) as f: f.write(change)
        if fresh: later.CONVERSATIONS = later.Cache(cache)
        got = [text for _, text, _ in later.parse_session(path)[0]]
        if got != want or [text for _, text, _ in later.parse_session(path)[0]] != want: unread.append((want, got))
    said(['a', 'b'], line('a') + line('b', 'assistant'), 'w', True)
    said(['a', 'b', 'c'], line('c'), fresh=True)
    said(['a', 'b', 'c'], line('d')[:20])
    said(['a', 'b', 'c', 'd'], line('d')[20:])
    said(['a', 'b', 'c', 'd', 'e'], line('e').strip())
    said(['a', 'b', 'c', 'd', 'e', 'f'], '\n' + line('f'))
    said(['x', 'y', 'z'], line('x') + line('y') + line('z' ) + ' ' * 5000 + '\n', 'w')
    said(['x', 'y', 'z', '[密钥]'], line('sk-' + 'q' * 20))
    # Only what is new may be read again.
    with open(path, 'r+') as f: f.write(line('X'))
    said(['x', 'y', 'z', '[密钥]', 'w'], line('w'))
    with open(cache, 'rb') as f: kept = f.read()
    if b'qqqq' in kept or os.name != 'nt' and os.stat(cache).st_mode & 0o77: unread.append(('a private cache without keys', 'something else'))
    later.CONVERSATIONS.keep(set())
    if later.CONVERSATIONS.get(path): unread.append(('forgotten', 'still there'))
    later.log = lambda **entry: None
    # Windows does not let go of a file that is open, so there it cannot be broken from outside either.
    if os.name != 'nt':
        later.CONVERSATIONS.db.close()
        with open(cache, 'wb') as f: f.write(b'broken' * 2000)
        for end in ('-wal', '-shm'):
            if os.path.exists(cache + end): os.remove(cache + end)
        said(['m'], line('m'), 'w', True)
        if os.path.exists(cache): unread.append(('a broken cache removed', 'still there'))
        said(['m', 'n'], line('n'), fresh=True)
with room() as folder:
    folder = later.real(folder)
    agents, home, later.agents.owner = later.agents, folder + '/home', owner
    agents.APPS, agents.HOME, agents.SHELL, agents.COPIES, agents.shell = home + '/apps', home, folder + '/shell.json', folder + '/copies', lambda again=False: said_by_shell
    said_by_shell = {}
    later.CONVERSATIONS = later.Cache(folder + '/cache.db')
    def look(key):
        agents.Agent.roots.cache_clear()
        return sorted(agents.BY_KEY[key].files().values())
    def talk(path, entries):
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, 'w') as f: f.writelines(json.dumps(e, ensure_ascii=False) + '\n' for e in entries)
        return path
    def expect(want, got):
        if want != got: unread.append((want, got))
    identifier = '019a0000-0000-7000-8000-00000000000'
    old, new = (talk(f'{place}/sessions/2026/12/29/rollout-{identifier}{n}.jsonl', [{}]) for n, place in ((1, home + '/.codex'), (2, folder + '/moved')))
    expect([old], look('codex'))
    said_by_shell['CODEX_HOME'] = folder + '/moved'; expect(sorted([old, new]), look('codex'))
    said_by_shell.clear(); agents.chosen['codex'] = [folder + '/moved']; expect(sorted([old, new]), look('codex'))
    talk(new.replace(identifier + '2', identifier + '1'), [{}, {}]); expect(2, len(look('codex')))
    agents.chosen.clear()
    kimi = talk(home + '/.kimi-code/sessions/work/session_1/agents/main/wire.jsonl', [
        {'type': 'turn.prompt', 'input': [{'type': 'text', 'text': '问'}], 'origin': {'kind': 'user'}, 'time': 1798500000000}, {'type': 'turn.prompt', 'input': [{'type': 'text', 'text': '系统'}], 'origin': {'kind': 'system_trigger'}, 'time': 1},
        {'type': 'context.append_loop_event', 'event': {'type': 'content.part', 'part': {'type': 'think', 'think': '想'}}, 'time': 1}, {'type': 'context.append_loop_event', 'event': {'type': 'content.part', 'part': {'type': 'text', 'text': '答'}}, 'time': 1798500001000}])
    with open(kimi.split('/agents/')[0] + '/state.json', 'w') as f: json.dump({'cwd': '/work'}, f)
    droid = talk(home + '/.factory/sessions/one.jsonl', [{'type': 'session_start', 'cwd': '/work'}, {'type': 'message', 'message': {'role': 'user', 'content': '<system-notification>x</system-notification>问'}, 'timestamp': 't'},
        {'type': 'message', 'message': {'role': 'user', 'content': '藏', 'visibility': 'llm_only'}}, {'type': 'message', 'message': {'role': 'assistant', 'content': [{'type': 'thinking', 'thinking': '想'}, {'type': 'text', 'text': '答'}]}, 'timestamp': 't'}])
    cursor = talk(home + '/.cursor/projects/work/agent-transcripts/a/a.jsonl', [{'role': 'user', 'message': {'content': [{'type': 'text', 'text': '<timestamp>Friday, Jul 10, 2026, 11:23 AM (UTC+8)</timestamp>\n<user_query>\n问\n</user_query>'}]}}, {'role': 'assistant', 'message': {'content': [{'type': 'text', 'text': '答'}]}}])
    talk(home + '/.cursor/projects/work/agent-transcripts/a/subagent.jsonl', [{}])
    talk(home + '/.cursor/chats/x/a/meta.json', [{'cwd': '/work'}])
    now = int(later.time.time() * 1000)
    database = home + '/.local/share/opencode/opencode.db'; os.makedirs(os.path.dirname(database))
    with later.sqlite3.connect(database) as db:
        db.executescript('create table session (id, parent_id, directory, title, time_updated); create table message (id, session_id, data, time_created); create table part (id, message_id, data)')
        db.executemany('insert into session values (?, ?, ?, ?, ?)', [('ses_1', None, '/work', 't', now), ('ses_2', 'ses_1', '/work', 't', now), ('ses_3', None, '/work', 't', 1000)])
        db.executemany('insert into message values (?, ?, ?, ?)', [('m1', 'ses_1', '{"role": "user"}', now), ('m2', 'ses_1', '{"role": "assistant"}', now + 1)])
        db.executemany('insert into part values (?, ?, ?)', [('p1', 'm1', '{"type": "text", "text": "问"}'), ('p2', 'm1', '{"type": "text", "text": "垫", "synthetic": true}'), ('p3', 'm2', '{"type": "text", "text": "答"}')])
    db.close()
    talk(home + '/.dsh/sessions/work/s1/session.v4.jsonl', [{'type': 'session', 'cwd': '/work'}, {'type': 'user/message', 'time': now, 'data': {'content': [{'type': 'text', 'text': '问'}], 'source': {'kind': 'user'}}},
        {'type': 'user/message', 'time': now, 'data': {'content': [{'type': 'text', 'text': '技能'}], 'source': {'kind': 'skill-catalog'}}}, {'type': 'assistant/message', 'time': now, 'data': {'message': {'content': [{'type': 'text', 'text': '答'}]}}}])
    talk(home + '/.dsh/sessions/work/s1/session.jsonl', [{'type': 'session', 'cwd': '/older'}])
    def whole(path, content):
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, 'w') as f: json.dump(content, f, ensure_ascii=False)
    def store(path, script, rows):
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with contextlib.closing(later.sqlite3.connect(path)) as db, db:
            db.executescript(script)
            for table, row in rows: db.execute(f"insert into {table} values ({', '.join('?' * len(row))})", row)
    text = lambda words, kind='text': [{'type': kind, 'text': words}]
    buddy = [{'type': 'message', 'role': 'user', 'content': text('<system-reminder>x</system-reminder><user_query>问</user_query>', 'input_text'), 'timestamp': now, 'cwd': '/work'}, {'type': 'message', 'role': 'user', 'content': text('垫', 'input_text'), 'providerData': {'isMeta': True}},
        {'type': 'reasoning', 'rawContent': text('想', 'reasoning_text')}, {'type': 'message', 'role': 'assistant', 'content': text('答', 'output_text'), 'timestamp': now}, {'type': 'custom-title', 'customTitle': '名字'}, {'type': 'ai-title', 'aiTitle': '猜的'}]
    talk(home + '/.workbuddy/projects/work/a.jsonl', buddy); talk(home + '/.workbuddy/projects/work/a/subagents/b.jsonl', buddy); talk(home + '/.codebuddy/projects/work/a.jsonl', buddy)
    editor = home + '/apps/CodeBuddyExtension/Data/u/CodeBuddyIDE/u/history/w/'
    whole(editor + 'index.json', {'conversations': [{'id': 'a', 'name': '名字'}]}); whole(editor + 'a/index.json', {'messages': [{'id': 'two'}, {'id': 'tool'}, {'id': 'one'}]})
    for name, role, content in (('two', 'user', text('<user_info>\nWorkspace Folder: /work\n</user_info><user_query>问</user_query>')), ('tool', 'tool', []), ('one', 'assistant', [{'type': 'reasoning', 'text': '想'}, *text('答')])): whole(f'{editor}a/messages/{name}.json', {'role': role, 'message': json.dumps({'role': role, 'content': content}), 'createdAt': '2026-07-10T03:23:00.000Z'})
    talk(home + '/.copilot/session-state/a/events.jsonl', [{'type': 'session.start', 'data': {'context': {'cwd': '/work'}}}, {'type': 'user.message', 'data': {'content': '问', 'source': 'user'}}, {'type': 'user.message', 'data': {'content': '技能', 'source': 'skill-x'}}, {'type': 'user.message', 'data': {'content': '派活', 'parentAgentTaskId': 'x'}}, {'type': 'assistant.message', 'data': {'content': '活', 'parentToolCallId': 'x'}}, {'type': 'assistant.message', 'data': {'content': '答'}}])
    with open(home + '/.copilot/session-state/a/workspace.yaml', 'w') as f: f.write('id: a\nname: 名字\n')
    claude = [{'type': 'user', 'cwd': '/work', 'message': {'content': '问'}}, {'type': 'assistant', 'message': {'content': text('答')}}, {'type': 'ai-title', 'aiTitle': '名字'}]
    for place in ('.qoder', '.qoder-cn', '.iflow'): talk(f'{home}/{place}/projects/work/a.jsonl', claude)
    piece = lambda kind, words, **about: {'timestamp': now // 1000, 'params': {'update': {'sessionUpdate': kind, 'content': {'type': 'text', 'text': words}, '_meta': about}}}
    for name, kind in (('a', None), ('b', 'subagent_x')):
        talk(f'{home}/.grok/sessions/work/{name}/updates.jsonl', [piece('user_message_chunk', '/compact', hostTurn=True), piece('user_message_chunk', '问'), piece('agent_thought_chunk', '想'), piece('agent_message_chunk', '答'), piece('agent_message_chunk', '完')])
        whole(f'{home}/.grok/sessions/work/{name}/summary.json', {'info': {'cwd': '/work'}, 'session_kind': kind, 'generated_title': '名字'})
    whole(home + '/.cline/data/sessions/a/a.json', {'cwd': '/work', 'metadata': {'title': '名字'}}); whole(home + '/.cline/data/sessions/a/sub.messages.json', {})
    whole(home + '/.cline/data/sessions/a/a.messages.json', {'messages': [{'role': 'user', 'ts': now, 'content': text('<mode_notice>x</mode_notice><user_input mode="act">问</user_input>')}, {'role': 'user', 'content': text('垫'), 'metadata': {'userRunSpan': 0}}, {'role': 'assistant', 'content': text('答')}]})
    pi = [{'type': 'session', 'cwd': '/work'}, {'type': 'message', 'message': {'role': 'user', 'content': '问'}}, {'type': 'message', 'message': {'role': 'assistant', 'content': text('答')}}]
    for place in ('.omp', '.stepcode'): talk(f'{home}/{place}/agent/sessions/work/2026_{identifier}1.jsonl', pi)
    zcode = [('session', ('a', None, 'interactive', '/work', '', now)), ('session', ('b', 'a', 'subagent_child', '/work', '', now)), ('message', ('m1', 'a', 1, '{"role": "user", "semantics": {"kind": "user_prompt"}}')), ('message', ('m2', 'a', 2, '{"role": "user", "semantics": {"kind": "todo_reminder"}}')), ('message', ('m3', 'a', 3, '{"role": "assistant"}'))]
    zcode += [('part', (m, n, json.dumps(p))) for m, n, p in (('m1', 1, *text('问')), ('m1', 2, {**text('垫')[0], 'synthetic': True}), ('m2', 1, *text('催')), ('m3', 1, *text('答')))]
    store(home + '/.zcode/cli/db/db.sqlite', 'create table session (id, parent_id, task_type, directory, title, time_updated); create table message (id, session_id, sequence, data); create table part (message_id, sequence, data)', zcode)
    store(home + '/.zcode/v2/tasks-index.sqlite', 'create table tasks (task_id, title, deleted)', [('tasks', ('a', '名字', 0))])
    said = [{'role': 'user', 'msg_content': '问', 'timestamp': now}, {'role': 'tool', 'msg_content': '垫'}, {'role': 'assistant', 'msg_content': text('答'), 'timestamp': now}]
    kept = lambda name, kind='chat': ('local_runtime_sessions', (name, '名字', '/work', now, 'shown', 0, None, kind))
    store(home + '/.minimax/v2/sqlite/runtime-state.sqlite', 'create table local_runtime_sessions (session_id, title, workspace_dir, updated_at_ms, visibility, archived, parent_session_id, session_kind); create table local_runtime_message_row_migrations (session_id); create table local_runtime_message_rows (id, session_id, data_json, created_at_ms); create table local_runtime_messages (session_id, display_messages_json)',
        [kept('a'), kept('b'), kept('c', 'cron'), ('local_runtime_message_row_migrations', ('a',)), *(('local_runtime_message_rows', (n, 'a', json.dumps(m), now)) for n, m in enumerate(said)), ('local_runtime_messages', ('b', json.dumps(said)))])
    os.makedirs(home + '/.gemini/tmp/work'); open(home + '/.gemini/tmp/work/.project_root', 'w').write('/work')
    words = lambda name, kind, content: {'id': name, 'type': kind, 'content': content}
    talk(home + '/.gemini/tmp/work/chats/a.jsonl', [{'sessionId': 'a'}, words('0', 'user', '<session_context>x'), words('1', 'user', text('问')), words('2', 'gemini', '错'), words('3', 'user', '不对'), {'$rewindTo': '3'}, words('2', 'gemini', '答'), {'$set': {'summary': '名字'}}])
    whole(home + '/.gemini/tmp/work/chats/b.json', {'sessionId': 'b', 'summary': '名字', 'messages': [words('1', 'user', '问'), words('2', 'gemini', '答')]})
    copied, fresh = ('opencode', 'dsh', 'zcode', 'mcode', 'codebuddy-ide', 'gemini'), ('workbuddy', 'codebuddy', 'codebuddy-ide', 'copilot', 'qoder', 'qoder-cn', 'iflow', 'grok', 'cline', 'omp', 'stepcode', 'zcode', 'mcode', 'gemini')
    for key in copied: agents.BY_KEY[key].refresh()
    for key in fresh:
        agent = agents.BY_KEY[key]; agents.Agent.roots.cache_clear()
        expect((key, False), (key, agent.is_empty()))
        for again in range(2):
            found = [later.parse_session(p) for p in agent.files().values()]
            expect((key, [([('user', '问'), ('assistant', '答完' if key == 'grok' else '答')], '/work')] * (2 if key in ('mcode', 'gemini') else 1)), (key, [([m[:2] for m in messages], place) for messages, place in found]))
        if key not in ('omp', 'stepcode'): expect((key, {'名字'}), (key, {agent.title(p)[0] for p in agent.files().values()}))
    for key in ('kimi', 'droid', 'cursor', 'opencode', 'dsh'):
        for again in range(2):
            found = [later.parse_session(p) for p in look(key)]
            expect((key, [([('user', '问'), ('assistant', '答')], '/work')]), (key, [([m[:2] for m in messages], place) for messages, place in found]))
    expect('2026-07-10T03:23:00Z', later.parse_session(cursor)[0][0][2])
    recent = {'m': later.time.time()}
    files = dict(later.session_files())
    expect([], later.unread_agents(files, {'kimi:session_1': recent, 'opencode:ses_1': recent, 'dsh:s1': recent}))
    os.rename(home + '/.kimi-code', folder + '/gone')
    expect(['missing'], [u['why'] for u in later.unread_agents(files, {'kimi:session_1': recent, 'pi:x': {'m': 1}})])
    for n in range(3): talk(f'{home}/.claude/projects/work/{n}.jsonl', [{'type': 'talk', 'said': 'x' * 3000}])
    expect(['unreadable'], [u['why'] for u in later.unread_agents(dict(later.session_files()), {'claude:0': recent})])
for want, got in unread: print('FAIL', got, 'instead of', want)
print('agents and conversations: all passed' if not unread else f'agents and conversations: {len(unread)} failed')

base = datetime.datetime(2026, 12, 29, 9, 0)
pinned = {
    '差旅报销 31 号截止，单子填好了。': '差旅报销{2026-12-31}截止，单子填好了。', '1 月 8 日和 小王 吃饭': '{2027-01-08}和 小王 吃饭', '1月27号前不上线': '{2027-01-27}前不上线',
    '3 小时后去看结果': '{+2026-12-29 12:00}去看结果', '半小时后': '{+2026-12-29 09:30}', '40 分钟后': '{+2026-12-29 09:40}', '3 天后': '{2027-01-01}',
    '明天下午 3 点开会': '{2026-12-30 15:00}开会', '今晚 8 点半': '{2026-12-29 20:30}', '周四发版': '{2026-12-31}发版', '下周一': '{2027-01-04}', '周一': '{2027-01-04}',
    '证书 2028 年 1 月 16 日到期': '证书{2028-01-16}到期', '明年 12 月 18 日前续费': '{2027-12-18}前续费', '2027年1月8日下午3点': '{2027-01-08 15:00}', '2027 年 2 月 30 日': '2027 年 2 月 30 日',
    '20:30左右送到': '{2026-12-29 20:30}左右送到', '上次备份是 12-24 凌晨': '上次备份是{2026-12-24}凌晨', '2026-12-28 查过': '{2026-12-28}查过', '{2026-12-31}截止': '{2026-12-31}截止',
    'Notes 2.1.3 和 12 月内': 'Notes 2.1.3 和 12 月内', '每周四、上周五': '每周四、上周五', '10 号楼': '10 号楼', '每天 9:00': '每天 9:00', '每 3 天后': '每 3 天后', 'B26 和 16:9': 'B26 和 16:9', '以后天天看': '以后天天看',
}
failed = [(text, later.pin(text, base), wanted) for text, wanted in pinned.items() if later.pin(text, base) != wanted]
for known, wanted in (((), '会员{2026-12-18}到期'), (('2027-12-18', None), '会员{2027-12-18}到期')):
    if later.pin('会员 12 月 18 日到期', base, known) != wanted: failed.append((known, later.pin('会员 12 月 18 日到期', base, known), wanted))
conversation = [('user', '12 月 31 日前提交报销。', '2026-12-24T08:00:00Z'), ('assistant', '后天把周报发出去，别忘了。', '2026-12-29T01:00:00Z')]
later.parse_session = lambda path: (conversation, '')
item = {'title': '交差旅报销', 'ask': '差旅报销{2026-12-31}截止，交了吗？', 'next': '提交报销', 'at': '2026-12-29T02:00:00Z'}
for wanted, changed in (('12 月 31 日前提交报销。', {}), ('后天把周报发出去，别忘了。', {'title': '发周报', 'ask': '周报{2026-12-31}要发出去', 'next': '发周报'}), ('', {'title': '约体检', 'ask': '体检 {2026-12-31}约满', 'next': '打电话'})):
    got = later.dated_words({**item, **changed}, '')['text']
    if got != wanted: failed.append((changed.get('title', item['title']), got, wanted))
class Then(datetime.datetime):
    moment = base
    @classmethod
    def now(cls, tz=None): return cls.moment
later.datetime.datetime = Then
said = [
    ('差旅报销{2026-12-31}截止', (2026, 12, 24, 9, 0), '差旅报销 12 月 31 日截止'), ('差旅报销{2026-12-31}截止', (2026, 12, 30, 23, 59), '差旅报销明天截止'), ('差旅报销{2026-12-31}截止', (2026, 12, 31, 0, 1), '差旅报销今天截止'),
    ('差旅报销{2026-12-31}截止', (2027, 1, 1, 9, 0), '差旅报销昨天截止'), ('{+2026-12-29 12:00}看结果', (2026, 12, 29, 9, 0), '3 小时后看结果'), ('{+2026-12-29 12:00}看结果', (2026, 12, 29, 10, 0), '2 小时后看结果'),
    ('{+2026-12-29 12:00}看结果', (2026, 12, 29, 11, 40), '20 分钟后看结果'), ('{+2026-12-29 12:00}看结果', (2026, 12, 29, 14, 0), '今天 12:00 看结果'), ('{2026-12-30 15:00}开会', (2026, 12, 29, 9, 0), '明天 15:00 开会'),
    ('Wiki {2027-01-13}后打不开', (2027, 1, 12, 9, 0), 'Wiki 1 月 13 日后打不开'), ('没有时间', (2026, 12, 29, 9, 0), '没有时间'),
]
for text, moment, wanted in said:
    Then.moment = datetime.datetime(*moment)
    if later.live(text) != wanted: failed.append((text, later.live(text), wanted))
# A slow Doubao must not hold up a collection: it stops in time and goes on from there. Played by a shell script, which Windows has not got.
with room() as home:
    if os.name != 'nt':
        os.mkdir(home + '/bin'); today = time.strftime('%Y-%m-%dT%H:%M:%S')
        with open(home + '/bin/doubao', 'w') as f:
            f.write('#!/bin/sh\nif [ "$1" = --list ]; then echo \'' + json.dumps({'result': {'sessions': [{'session_id': str(n), 'updated_at': today} for n in range(6)]}}) + '\'; else echo "[]"; fi\n')
        os.chmod(home + '/bin/doubao', 0o700)
        os.environ['PATH'] = home + '/bin:' + os.environ['PATH']; later.ROOT = home
        fetched = lambda: len(os.listdir(home + '/doubao'))
        clock, ticks = time.monotonic, iter(range(100)); time.monotonic = lambda: next(ticks)
        first = (later.fetch_doubao(3), fetched()); time.monotonic = clock; second = (later.fetch_doubao(30), fetched())
        if first != (False, 3) or second != (True, 6): failed.append(('a slow Doubao', (first, second), 'three, then all'))
        later.ends['at'] = time.monotonic() + 0.1; began = time.monotonic()
        with contextlib.suppress(Exception): later.doubao('--export', '1', timeout=later.within(300))
        if time.monotonic() - began > 2: failed.append(('a call after the end of a collection', time.monotonic() - began, 'at most a second'))
for text, got, wanted in failed: print('FAIL', text, '->', got, 'instead of', wanted)
print('times: all passed' if not failed else f'times: {len(failed)} failed'); sys.exit(bool(failed or unread))
