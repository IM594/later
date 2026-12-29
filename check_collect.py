#!/usr/bin/python3 -I
# The whole command in a home folder of its own, with a model played by a small local server. Run by ./check.sh.
import datetime, http.server, json, os, subprocess, sys, tempfile, threading, time

HERE = os.path.dirname(os.path.abspath(__file__))
heard, script = [], {'status': 200, 'judge': True, 'told': {}, 'verdict': {}}


class Model(http.server.BaseHTTPRequestHandler):
    def log_message(self, *args): pass
    def do_POST(self):
        asked = json.loads(self.rfile.read(int(self.headers['Content-Length'])))
        text = asked['messages'][1]['content']
        heard.append({'path': self.path, 'key': self.headers.get('Authorization'), 'text': text})
        status = 404 if self.path != '/v1/chat/completions' else script['status']
        if '"word"' in text: said = {'word': '好'}
        elif '"required": ["text"]' in text: said = {'text': '把周报发给组里。'}
        elif '"keep_button"' in text: said = {'reply': '好', 'title': None, 'ask': None, 'stop': None, 'next': None, 'due': None, 'when': None, 'keep_button': True, **script['told']}
        elif '"verdicts"' in text:
            said = {'verdicts': [{'n': 0, 'loss': '会晚', 'keep': True, 'urgent': False, 'ask': '周报写好了。发出去吗？', 'same': None, 'start': None, 'due': None, **script['verdict']}]}
            if not script['judge']: status = 429
        elif '"add"' in text: said = {'add': [{'title': '发周报', 'ask': '周报写好了。发吗？', 'yes': None, 'stop': '写好了', 'next': '发周报', 'kind': 'do', 'why': '会晚', 'quote': '周报我写好了，就等你发出去', 'due': None, 'when': None, 'reply': None}], 'done': [], 'fired': []}
        else: said = {'state': 'none', 'title': None, 'stop': None, 'ask': None, 'yes': None, 'reply': None, 'loss': None, 'due': None, 'words': [], 'quote': None, 'settled': False}
        body = json.dumps({'choices': [{'message': {'content': '<think>{想}</think>```json\n' + json.dumps(said, ensure_ascii=False) + '\n```'}}]} if status == 200 else {'error': {'message': 'no'}}).encode()
        self.send_response(status); self.send_header('Content-Length', str(len(body))); self.end_headers(); self.wfile.write(body)


server = http.server.ThreadingHTTPServer(('127.0.0.1', 0), Model)
threading.Thread(target=server.serve_forever, daemon=True).start()
failed = []


def expect(name, got, wanted=True):
    if got != wanted: failed.append(f'{name}: {got!r} instead of {wanted!r}')


IS_WINDOWS = os.name == 'nt'
sys.path.insert(0, HERE); sys.dont_write_bytecode = True
import system

with tempfile.TemporaryDirectory(**({'ignore_cleanup_errors': True} if IS_WINDOWS else {})) as home:
    home = system.real(home)
    root, shell = home + ('/Library/Application Support/later' if system.IS_MAC else '/AppData/Roaming/Later' if IS_WINDOWS else '/.local/share/later'), home + '/shell'
    # Windows gives every program the user's variables; elsewhere the shell is asked.
    around = {**os.environ, 'USERPROFILE': home, 'APPDATA': home + '/AppData/Roaming', 'LOCALAPPDATA': home + '/AppData/Local', 'OPENAI_API_KEY': 'sk-shellsecret1234567890'} if IS_WINDOWS else {'HOME': home, 'SHELL': shell, 'PATH': '/usr/bin:/bin'}
    os.makedirs(root)
    with open(shell, 'w') as f: f.write('#!/bin/sh\necho OPENAI_API_KEY=sk-shellsecret1234567890\n')
    os.chmod(shell, 0o700)
    # Reminders are handed to an app that is said to be running, so that none of them reaches the real screen.
    with open(root + '/banners.pid', 'w') as f: f.write(str(os.getpid()))
    quiet = {'quiet': [24, 0]}
    with open(root + '/config.json', 'w') as f: json.dump(quiet, f)

    def later(*arguments, **request):
        done = subprocess.run([sys.executable, '-I', '-X', 'utf8', HERE + '/later', *arguments], input=json.dumps(request), capture_output=True, text=True, timeout=30, cwd=home, env=around, encoding='utf8')
        return done.returncode, done.stdout, done.stderr
    def kept(name, default=None):
        path = os.path.join(root, name)
        return json.load(open(path)) if os.path.exists(path) else default
    def talk(name, *said, ago=3600):
        path = f'{home}/.claude/projects/work/{name}.jsonl'
        os.makedirs(os.path.dirname(path), exist_ok=True)
        at = datetime.datetime.fromtimestamp(time.time() - ago, datetime.timezone.utc).strftime('%Y-%m-%dT%H:%M:%SZ')
        with open(path, 'a') as f: f.writelines(json.dumps({'type': role, 'message': {'content': text}, 'timestamp': at, 'cwd': '/Users/someone/work'}, ensure_ascii=False) + '\n' for role, text in said)
        os.utime(path, (time.time() - ago,) * 2)
    def due_yesterday():
        data = kept('items.json')
        data['items'][0]['from'] = (datetime.date.today() - datetime.timedelta(1)).isoformat(); data['notices'] = []
        with open(root + '/items.json', 'w') as f: json.dump(data, f)
    waits = lambda: bool(kept('items.json')['items'][0].get('from'))

    talk('old', ('user', '以前的事'), ('assistant', '以前的回答，已经说完了'))
    expect('collecting before anyone agreed', later('collect')[0], 0)
    expect('nothing is read or sent before that', (heard, os.path.exists(root + '/conversations.db'), kept('cursors.json')), ([], False, None))
    later('add', '续域名', '--ask', '域名快到期了。去续费。', '--stop', '没续', '--next', '续费', '--why', '会丢域名')
    expect('an agent can write without a model', [i['title'] for i in kept('items.json')['items']], ['续域名'])
    due_yesterday(); later('collect'); expect('reminders work without a model', (waits(), kept('items.json')['banner']['body']), (False, '域名快到期了。去续费。'))

    address = f'127.0.0.1:{server.server_port}'
    expect('a wrong address is named', later('use', engine='api', address='127.0.0.1:9', model='m', secret='k')[:2], (1, 'address'))
    expect('a key is not sent in the open', later('use', engine='api', address='http://example.com', model='m', secret='k')[:2], (1, 'address'))
    script['status'] = 401; expect('a wrong key is named', later('use', engine='api', address=address, model='m', secret='k')[:2], (1, 'key'))
    expect('nothing is saved until it works', kept('config.json'), quiet)
    script['status'] = 200; expect('taken once it answers', later('use', engine='api', address=address, model='m', secret='k-1')[:2], (0, ''))
    expect('the whole address is found', kept('config.json')['api'], {'address': f'http://{address}/v1/chat/completions', 'model': 'm'})
    expect('the key is private', (open(root + '/api-key').read(), IS_WINDOWS or os.stat(root + '/api-key').st_mode & 0o77), ('k-1', IS_WINDOWS or 0))
    heard.clear(); later('use', engine='api', address=address, model='n'); expect('a saved key is used again', {h['key'] for h in heard}, {'Bearer k-1'})
    heard.clear(); later('use', engine='api', address=address.replace('127.0.0.1', 'localhost'), model='n'); expect('but never at another address', {h['key'] for h in heard}, {None})
    later('use', engine='api', address=address, model='m', secret='k-1')
    expect('the app gets no key', (json.loads(later('settings')[1])['hasKey'], 'k-1' in later('settings')[1]), (True, False))

    heard.clear(); expect('the first run only marks where things are', 'baseline' in later('collect')[1])
    expect('and sends no conversation', [('以前的' in h['text'], '续域名' in h['text']) for h in heard], [(False, True)])
    talk('new', ('user', '帮我写周报，密钥是 sk-abcdefgh12345678'), ('assistant', '周报我写好了，就等你发出去。' + '说明' * 40))
    script['judge'] = False; due_yesterday(); result = later('collect')
    expect('reminders survive a model that gave up', waits(), False)
    expect('what stood in the way is told', kept('items.json')['trouble'], {'name': '自定义 API', 'why': 'quota'})
    expect('the conversation is not lost', len(kept('items.json')['items']), 1)
    script['judge'] = True; later('collect')
    expect('it is picked up the next time', [i['title'] for i in kept('items.json')['items']], ['续域名', '发周报'])
    expect('and the trouble is over', kept('items.json')['trouble'], None)
    expect('no key leaves in a conversation', any('abcdefgh' in h['text'] for h in heard), False)

    weekly = kept('items.json')['items'][1]['id']; done = datetime.datetime.now(datetime.timezone.utc).strftime('%Y-%m-%dT%H:%M:%SZ')
    later('patch', items={weekly: {'done': done, 'doneBy': '你划掉的'}}); talk('new', ('user', '周报写好了吗'), ('assistant', '周报我写好了，就等你发出去。' + '再说一遍' * 20), ago=3000); later('collect')
    expect('what was said before it was finished does not bring it back', [i['title'] for i in kept('items.json')['items']], ['续域名', '发周报']); expect('and the record says so', json.loads(later('sent')[1])['entries'][0]['came'], '未收录“发周报”，说完这段对话之后，你已经做完了'); expect('the model is told what is over', any('刚了结的：\n- ' + weekly in h['text'] for h in heard))
    later('patch', items={weekly: {'done': (datetime.datetime.now(datetime.timezone.utc) - datetime.timedelta(hours=2)).strftime('%Y-%m-%dT%H:%M:%SZ')}}); talk('new', ('user', '又要发一份'), ('assistant', '周报我写好了，就等你发出去。' + '新的一份' * 20), ago=2400); later('collect')
    expect('what is said afterwards does', [i['title'] for i in kept('items.json')['items']], ['续域名', '发周报', '发周报'])
    again = kept('items.json')['items'][2]['id']; later('tell', id=again, text='我发了没'); expect('asked whether it is done, the earlier press is known', '他自己点了“做完了”' in heard[-1]['text'])
    later('patch', items={weekly: {'done': None, 'doneBy': None}, again: {'done': done}})

    def tell(text, **told):
        script['told'] = told; item = [i for i in kept('items.json')['items'] if i['id'] == weekly][0]
        answer, before = json.loads(later('tell', id=weekly, text=text)[1]), item.get('brief')
        # The prompt for a changed item is written behind the user's back.
        until = time.time() + 10
        while answer['did'] == 'changed' and time.time() < until and next(i for i in kept('items.json')['items'] if i['id'] == weekly).get('brief') == before: time.sleep(0.05)
        return answer, next((i for i in kept('items.json')['items'] if i['id'] == weekly), None), item
    weekly = kept('items.json')['items'][1]['id']
    answer, now, old = tell('给老板的发了，密钥 sk-abcdefgh12345678', did='changed', title='发周报给组里', ask='组里那份还没发。发吗？', stop='老板那份发了', next='发给组里')
    expect('a sentence changes the card', (now['title'], now['ask'], now['told'][0]['reply']), ('发周报给组里', '组里那份还没发。发吗？', '好'))
    expect('without a key in it', 'abcdefgh' in json.dumps(now) + heard[-1]['text'], False)
    later('patch', items={weekly: answer['undo']}); expect('taken back', {**kept('items.json')['items'][1], 'told': 0, 'brief': 0}, {**old, 'told': 0, 'brief': 0})
    answer, now, old = tell('下周一弄', did='later', when='2099-01-05'); expect('put off', now['from'], '2099-01-05'); later('patch', items={weekly: answer['undo']})
    answer, now, old = tell('稿子在哪', did='answer'); expect('a question changes nothing', {**now, 'told': 0}, {**old, 'told': 0}); expect('what was said before is known', '老板的发了' in heard[-1]['text'])
    answer, now, old = tell('改一下', did='changed'); expect('a change without words changes nothing', now['title'], old['title'])
    answer, now, old = tell('都发了', did='done'); expect('done', (bool(now['done']), now['doneBy']), (True, '你说：“都发了”')); later('patch', items={weekly: answer['undo']}); expect('and open again', 'done' in kept('items.json')['items'][1], False)
    script['status'] = 429; answer, now, old = tell('发了一半'); expect('nobody to understand it: the words are kept', (answer['did'], answer['why'], now['told'][-1]['text']), ('kept', 'quota', '发了一半')); script['status'] = 200

    later('collect'); given = later('handoff', id=weekly)[1]
    expect('a prompt is ready before it is wanted', (given.startswith('把周报发给组里。'), 'later done ' + weekly in given, 'new.jsonl' in given), (True, True, True))
    expect('with the decision', '我的决定：发' in later('handoff', id=weekly, text='发')[1])
    count = len(heard); later('collect'); expect('and written once', len(heard), count)
    later('patch', items={weekly: {'next': '发给老板'}}); expect('an outdated one is not handed over', later('handoff', id=weekly)[1].startswith('发给老板\n\n现在的情况：'))

    record = json.loads(later('sent')[1]); whats = {e['what'] for e in record['entries']}
    expect('everything asked is on record', {'提取待办', '筛选待办', '处理你的留言'} <= whats, True)
    expect('and so is what got no answer', any(e['came'] == '请求失败' for e in record['entries']))
    asked = next(e for e in record['entries'] if e['what'] == '提取待办'); whole = json.loads(later('sent', str(asked['id']))[1])
    expect('word for word', any(whole['text'] in h['text'] for h in heard) and whole['answer'][:1], '{'); expect('with what came of it', asked['came'].startswith('发现“') or asked['came'] == '未发现待办')
    expect('without a key in it', 'abcdefgh' in json.dumps([json.loads(later('sent', str(e['id']))[1]) for e in record['entries']]), False)
    items = kept('items.json'); later('clear'); after = json.loads(later('sent')[1])
    expect('cleared, the items stay', (after['entries'], kept('items.json') == items), ([], True)); expect('nothing is looked at twice after that', later('collect')[1].startswith('checked 0'))

    later('prefer', quiet=[23, 7], skip=['/Users/someone/work']); expect('preferences', (kept('config.json')['quiet'], kept('config.json')['api']['model']), ([23, 7], 'm'))
    talk('skipped', ('user', '帮我写周报'), ('assistant', '周报我写好了，就等你发出去。' + '说明' * 40)); heard.clear(); later('collect')
    expect('a skipped folder is not sent', [h for h in heard if '"add"' in h['text']], [])
    later('prefer', skip=[], unread=['claude']); talk('hidden', ('user', '帮我写周报'), ('assistant', '周报我写好了，就等你发出去。' + '说明' * 40)); heard.clear(); later('collect')
    expect('an agent that is switched off is not read', (heard, [a['isRead'] for a in json.loads(later('settings')[1])['agents']]), ([], [False]))
    later('prefer', unread=[]); later('collect'); expect('and starts from now when it is switched on again', [h for h in heard if '"add"' in h['text']], [])
    later('prefer', perDay=0); due_yesterday(); before = kept('items.json').get('banner'); later('collect')
    expect('no reminders when none are wanted', (waits(), kept('items.json').get('banner'), kept('items.json')['notices']), (False, before, []))
    ahead = lambda n: (datetime.date.today() + datetime.timedelta(n)).isoformat()
    def dated(title, due=None, when=None, **verdict):
        script['verdict'] = verdict; later('add', title, '--ask', title, '--stop', '在等', '--next', '去看', '--why', '会晚', *(['--due', due] if due else []), *(['--when', when] if when else [])); script['verdict'] = {}
        item = next(i for i in kept('items.json')['items'] if i['title'] == title); return item.get('from'), item.get('due')
    expect('a day on which something begins is no deadline', dated('报数据', due=ahead(2), start=ahead(2)), (ahead(2), None))
    expect('a deadline shows at once', dated('交自评', due=ahead(2), start=None), (None, ahead(2)))
    expect('a far deadline waits until a week before', dated('用额度', due=ahead(60), start=None), (ahead(53), ahead(60)))
    expect('a condition stays one', dated('等发版', when='发版后', start=ahead(3)), (None, None))
    data = kept('items.json'); told = next(i for i in data['items'] if i['title'] == '报数据')['id']; later('patch', items={told: {'from': ahead(0)}}); later('collect'); now = next(i for i in kept('items.json')['items'] if i['id'] == told)
    expect('and comes up on its day', (now.get('from'), now['came']), (None, ahead(0)))
    own = next(i for i in kept('items.json')['items'] if i['title'] == '交自评')['id']; script['told'] = {'did': 'later', 'when': ahead(2)}; later('tell', id=own, text='那天才能做，不是截止'); now = next(i for i in kept('items.json')['items'] if i['id'] == own)
    expect('told that it was no deadline', (now['from'], now.get('due')), (ahead(2), None))
    os.makedirs(home + '/.codex', exist_ok=True); shown = lambda: json.loads(later('settings')[1])['linked']
    where = [home + '/.local/bin/later' + ('.cmd' if IS_WINDOWS else ''), home + '/.claude/skills/later', home + '/.codex/skills/later']
    before = shown(); later('link', 'on'); expect('agents find the command and the skill', (before, shown(), [os.path.exists(w) for w in where], open(where[1] + '/SKILL.md').read() == open(HERE + '/skill/SKILL.md').read(), subprocess.run([where[0], 'list'], capture_output=True, env=around).returncode), (False, True, [True] * 3, True, 0))
    later('link', 'on'); expect('twice does no harm', shown())
    later('link', 'off'); expect('and no longer', (shown(), [os.path.lexists(w) for w in where]), (False, [False] * 3))
    os.makedirs(where[1]); code, why, _ = later('link', 'on'); expect('a skill of the same name that is not ours stays', (code, why.startswith('taken ') and why.endswith('/.claude/skills/later\n'), os.path.isdir(where[1]), os.path.lexists(where[0])), (1, True, True, False)); os.rmdir(where[1])
    later('use', engine='none'); heard.clear(); talk('late', ('user', '再写'), ('assistant', '写好了')); later('collect')
    expect('switched off: nothing is sent', heard, [])
    expect('the shell\'s keys are not stored', 'shellsecret' in open(root + '/shell.json').read(), False)
    expect('nor logged', any(secret in open(root + '/log.jsonl').read() for secret in ('k-1', 'shellsecret')), False)

for line in failed: print('FAIL', line)
print('collecting: all passed' if not failed else f'collecting: {len(failed)} failed')
raise SystemExit(bool(failed))
