"""Isolated desktop bridge checks. No remote model requests."""
import json, os, pathlib, subprocess, sys, tempfile
from pathlib import Path
binary = Path(sys.argv[1] if len(sys.argv)>1 else "target/release/op-nova").resolve()
if len(sys.argv)>1 and sys.argv[1]=="--provider":
    for line in sys.stdin:
        event=json.loads(line)
        if 'id' not in event:continue
        if event['method']=='initialize': result={'protocolVersion':'2025-06-18','capabilities':{'tools':{}},'serverInfo':{'name':'fixture','version':'1'}}
        else:
            arg=event["params"]["arguments"]
            assert event['params']['name']=='render' and arg["prompt"]=="calibration"
            result={'structuredContent':{'name':'测试球','parts':[{'id':'target','kind':'sphere'}]}}
        print(json.dumps({'jsonrpc':'2.0','id':event['id'],'result':result}),flush=True)
    sys.exit(0)
with tempfile.TemporaryDirectory() as wd:
    env=dict(os.environ,OP_NOVA_HOME=wd)
    command=[str(binary),"--project",os.path.join(wd,'project')]
    def call(name,**args):
        return json.loads(subprocess.check_output([*command,name,json.dumps(args)],env=env,timeout=10))
    Path(wd,'tools.json').write_text(json.dumps([
        dict(name="MCP Test",kind="model",command=sys.executable,args=[str(Path(__file__).resolve()),"--provider"],tool="render"),
        dict(name="CLI Test",kind="text",command=sys.executable,args=["-c","import sys,json;print(json.load(sys.stdin)['prompt'].upper())"])
    ]))
    assert len(call('init')['assets'])==6
    call('select',kind='text',provider='CLI Test')
    assert call('generate',kind='text',prompt='probe')['text']=='PROBE'
    call('select',kind='model',provider='MCP Test')
    sample=call('generate',kind='model',prompt='calibration')['file']
    assert call('inspect',file=sample)['parts'][0]['kind']=='sphere'
    print("external CLI and MCP adapters OK")
    p=subprocess.Popen(command+["mcp"],env=env,stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True)
    def send(idx,method,**params):
        payload={'jsonrpc':'2.0','method':method,'params':params}
        if idx:payload['id']=idx
        print(json.dumps(payload),file=p.stdin,flush=True)
        if idx:
            data=json.loads(p.stdout.readline())
            assert data['id']==idx
            return data['result']
    assert send(1,'initialize',protocolVersion='2025-06-18')['serverInfo']['name']=='op-nova'
    send(None,'notifications/initialized')
    tools = send(2,'tools/list')['tools']
    assert len(tools)==16 and any(t['name']=='publish' for t in tools)
    patch={'file':sample,'part':'target','patch':{'color':'#3050ee'}}
    assert not send(3,'tools/call',name='patch',arguments=patch).get('isError',False)
    assert call('inspect',file=sample)['parts'][0]['color']=='#3050ee'
    assert send(4,'tools/call',name='patch',arguments=dict(patch,patch={'at':[99999,0,0]}))['isError']
    platforms = send(5, 'tools/call', name='publish', arguments={'op':'list'})
    assert 'structuredContent' not in platforms
    assert json.loads(platforms['content'][0]['text']) == call('publish', op='list')
    assets = send(6, 'tools/call', name='assets', arguments={})
    assert assets['structuredContent'] == json.loads(assets['content'][0]['text']) == call('assets')
    assert Path(call('export',file=sample)['path']).read_bytes().startswith(b'glTF')
    p.stdin.close(); assert p.wait(timeout=3)==0
    print("MCP server handshake, sixteen tools, named edits, validation and CLI roundtrip OK")
