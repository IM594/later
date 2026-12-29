"""Who judges what is worth keeping: a model command the user already has, or an API of their own. One class per engine, listed in ENGINES."""
import contextlib, ipaddress, json, os, re, shutil, subprocess, tempfile, urllib.error, urllib.parse, urllib.request

import agents, system
from system import ROOT

KEY = ROOT + '/api-key'
RULES = '不要使用任何工具，不要读写文件，只根据下面的文字回答。只输出一个 JSON 对象，不加解释，不加代码块。它必须符合这个 JSON Schema：\n'


# `why` is one of login, quota, model, key, address, missing, format or other, so that the user is told what to do about it.
class Trouble(RuntimeError):
    def __init__(self, why, detail=''): super().__init__(f'later: model call failed ({why}): {detail[:300]}'); self.why = why


def why(text):
    text = text.lower()
    for kind, signs in (('quota', ('usage limit', 'rate limit', 'rate_limit', 'quota', 'insufficient', 'credit balance', 'too many requests', '429', '额度', '余额')),
                        ('login', ('/login', 'not logged in', 'log in', 'login', 'unauthorized', '401', 'authentication', 'oauth', 'invalid api key', '未登录', '登录')),
                        ('model', ('model_not_found', 'not supported', 'does not exist', 'model not found', 'no access to model'))):
        if any(sign in text for sign in signs): return kind
    return 'other'


def check(value, schema, where='answer'):
    kinds = {'object': dict, 'array': list, 'string': str, 'integer': int, 'boolean': bool, 'null': type(None)}
    allowed = schema['type'] if isinstance(schema['type'], list) else [schema['type']]
    if not any(isinstance(value, kinds[k]) and not (k == 'integer' and isinstance(value, bool)) for k in allowed): raise ValueError(f'{where} is not {allowed}')
    if 'enum' in schema and value not in schema['enum']: raise ValueError(f'{where} is not one of {schema["enum"]}')
    if isinstance(value, dict):
        for name in schema.get('required', []):
            if name not in value: raise ValueError(f'{where}.{name} is missing')
        for name, inner in schema.get('properties', {}).items():
            if name in value: check(value[name], inner, f'{where}.{name}')
    if isinstance(value, list):
        for n, entry in enumerate(value): check(entry, schema['items'], f'{where}[{n}]')
    return value


def parsed(content, schema):
    found = re.search(r'\{.*\}', re.sub(r'<think>.*?</think>', '', content or '', flags=re.S), re.S)
    try: return check(json.loads(found[0] if found else ''), schema)
    except ValueError as error: raise Trouble('format', str(error))


# Only what a command needs to reach its model, as the user's own terminal has it. Keys are asked for when they are used and never stored.
def surroundings():
    known = agents.shell()
    names = known.get('KEYS', '').split()
    return {**os.environ, **{name: value for name, value in known.items() if name in agents.PROXIES and name not in os.environ}, **(agents.shell_now(tuple(names)) if names else {})}


# Replaced by the command, which knows how long a collection may still take.
def within(seconds): return seconds


class Engine:
    key = name = command = ''
    # One looks through conversations, one decides, and a quick one listens to what is said to a card; all can be set by hand in config.json.
    models = ('', '', '')
    def is_here(self, config): return bool(shutil.which(self.command))
    def ask(self, model, system, prompt, schema, config): raise NotImplementedError


class Claude(Engine):
    key, name, command, models = 'claude', 'Claude Code', 'claude', ('haiku', 'sonnet', 'haiku')

    def ask(self, model, system, prompt, schema, config):
        done = subprocess.run([*system.program(self.command), '-p', '--model', model, '--safe-mode', '--tools', '', '--no-session-persistence', '--strict-mcp-config', '--output-format', 'json', '--system-prompt', system, '--json-schema', json.dumps(schema)],
                              input=prompt, capture_output=True, text=True, timeout=within(240), cwd=empty(), env=surroundings())
        try: answer = json.loads(done.stdout)
        except ValueError: raise Trouble(why(done.stderr or done.stdout), done.stderr or done.stdout)
        if isinstance(answer, list): answer = answer[-1]
        if answer.get('is_error') or not isinstance(answer.get('structured_output'), dict): raise Trouble(why(str(answer.get('result'))), str(answer.get('result')))
        return check(answer['structured_output'], schema)


class Codex(Engine):
    key, name, command, models = 'codex', 'Codex', 'codex', ('low', 'medium', 'low')

    # The model setting is how hard it thinks; which model is left to Codex, as not every plan has the same ones.
    def ask(self, model, system, prompt, schema, config):
        home = next(filter(os.path.isdir, agents.BY_KEY['codex'].homes()), '')
        settings = open(home + '/config.toml').read() if os.path.exists(home + '/config.toml') else ''
        # The user's own settings start servers and hooks; they are only needed where they name another provider.
        extras = [] if re.search(r'^\s*(model_provider|openai_base_url)\s*=', settings, re.M) else ['--ignore-user-config']
        with tempfile.TemporaryDirectory() as folder:
            form, said = folder + '/form.json', folder + '/said.txt'
            with open(form, 'w') as f: json.dump(strict(schema), f)
            done = subprocess.run([*system.program(self.command), 'exec', '--ephemeral', '--skip-git-repo-check', '--sandbox', 'read-only', *extras, '--ignore-rules', '--disable', 'apps', '--disable', 'plugins', '--disable', 'shell_tool',
                                   '-c', f'model_reasoning_effort={model}', '-c', 'project_doc_max_bytes=0', '--output-schema', form, '--output-last-message', said, '--json', '-'],
                                  input=f'{system}\n\n不要使用任何工具，只根据下面的文字回答。\n\n{prompt}', capture_output=True, text=True, timeout=within(300), cwd=empty(), env=surroundings())
            answer = open(said).read() if os.path.exists(said) else ''
        if not answer:
            errors = [line for line in done.stdout.splitlines() if '"turn.failed"' in line or '"type":"error"' in line]
            raise Trouble(why(errors[-1] if errors else done.stderr), errors[-1] if errors else done.stderr[-300:])
        return parsed(answer, schema)


# The shape Codex insists on: every field named as required and none besides.
def strict(schema):
    schema = dict(schema)
    if 'properties' in schema: schema.update(properties={name: strict(inner) for name, inner in schema['properties'].items()}, required=list(schema['properties']), additionalProperties=False)
    if 'items' in schema: schema['items'] = strict(schema['items'])
    return schema


class Doubao(Engine):
    key, name, command, models = 'doubao', '豆包', 'doubao', ('person-deepseek-v4-1-flash-261017@medium', 'person-qwen4-max@low', 'person-deepseek-v4-1-flash-261017@low')
    # Set by the command, which also clears away the conversations this leaves behind.
    run = None
    def ask(self, model, system, prompt, schema, config): return parsed(self.run(model, f'{system}\n\n{RULES}{json.dumps(schema, ensure_ascii=False)}\n\n{prompt}'), schema)


class Straight(urllib.request.HTTPRedirectHandler):
    # The key must not follow to another address.
    def redirect_request(self, *args): return None


# Any address that speaks OpenAI's chat completions, which most providers and local models do.
class Api(Engine):
    key, name = 'api', '自定义 API'
    def is_here(self, config): return True

    def ask(self, model, system, prompt, schema, config):
        text = f'{RULES}{json.dumps(schema, ensure_ascii=False)}\n\n{prompt}'
        for again in (True, False):
            try: return parsed(self.say(config, system, text), schema)
            except Trouble as trouble:
                if not again or trouble.why != 'format': raise

    def say(self, config, system, text):
        address, key = config['api']['address'], config['api']['key'] if 'key' in config['api'] else saved_key()
        place = urllib.parse.urlsplit(address)
        is_near = is_local(place.hostname or '')
        if place.scheme != 'https' and not (place.scheme == 'http' and is_near): raise Trouble('address', 'only https, or http on this computer or the local network')
        headers = {'Content-Type': 'application/json', **({'Authorization': f'Bearer {key}'} if key else {})}
        body = json.dumps({'model': config['api']['model'], 'messages': [{'role': 'system', 'content': system}, {'role': 'user', 'content': text}], 'stream': False}).encode()
        proxies = {} if is_near else {**urllib.request.getproxies(), **{name.lower()[:-6]: value for name, value in agents.shell().items() if name.lower() in ('http_proxy', 'https_proxy') and value.startswith('http')}}
        try:
            with urllib.request.build_opener(Straight, urllib.request.ProxyHandler(proxies)).open(urllib.request.Request(address, body, headers), timeout=within(240)) as answer: said = json.load(answer)
            return said['choices'][0]['message']['content']
        except urllib.error.HTTPError as error:
            detail = error.read(2000).decode(errors='ignore')
            raise Trouble({401: 'key', 403: 'key', 402: 'quota', 429: 'quota'}.get(error.code) or ('model' if 'model' in detail.lower() and error.code in (400, 404) else 'address' if error.code in (301, 302, 307, 308, 404, 405) else 'other'), f'{error.code} {detail}')
        except (OSError, ValueError, KeyError, IndexError, TypeError) as error: raise Trouble('address', f'{type(error).__name__}: {error}')


def saved_key():
    with contextlib.suppress(FileNotFoundError), open(KEY) as f: return f.read().strip()
    return ''


# One short question; only an engine that answers it is taken.
def attempt(engine, config):
    schema = {'type': 'object', 'required': ['word'], 'properties': {'word': {'type': 'string'}}}
    if not engine.is_here(config): raise Trouble('missing')
    places = addresses(config['api']['address']) if engine.key == 'api' else [None]
    for place in places:
        if place: config = {**config, 'api': {**config['api'], 'address': place}}
        try: engine.ask(engine.models[0], '照要求回答。', 'word 填“好”。', schema, config); return config
        except Trouble as trouble:
            if trouble.why != 'address' or place == places[-1]: raise
        except subprocess.TimeoutExpired: raise Trouble('other', 'no answer in time')


def is_local(host):
    if host == 'localhost' or host.endswith('.local'): return True
    with contextlib.suppress(ValueError): return ipaddress.ip_address(host).is_private
    return False


# What people paste: the provider's front address, the one ending in /v1, or the whole of it.
def addresses(text):
    text = text.strip().rstrip('/')
    if '://' not in text: text = ('http://' if is_local(re.split(r'[:/]', text)[0]) else 'https://') + text
    if text.endswith('/chat/completions'): return [text]
    return [text + '/chat/completions', *([] if re.search(r'/v\d+$', text) else [text + '/v1/chat/completions'])]


def empty():
    folder = ROOT + '/empty'
    os.makedirs(folder, exist_ok=True)
    return folder


ENGINES = [Claude(), Codex(), Doubao(), Api()]
BY_KEY = {engine.key: engine for engine in ENGINES}
