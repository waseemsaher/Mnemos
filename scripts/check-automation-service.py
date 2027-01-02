"""Linux integration check against compiled programs and synthetic data only."""
import argparse
import json
import os
from pathlib import Path
import socket
import struct
import subprocess
import tempfile
import time


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('binaries', type=Path)
    parser.add_argument('--backup-timer', action='store_true')
    args = parser.parse_args()
    binaries = args.binaries.resolve(strict=True)
    secret = b'fictional-service-only-passphrase\n'
    with tempfile.TemporaryDirectory(prefix='mnemos-service-check-') as tmp:
        root = Path(tmp)
        runtime = root / 'run'
        snapshots = root / 'snapshots'
        runtime.mkdir(mode=0o700)
        snapshots.mkdir(mode=0o700)
        env = dict(os.environ, HOME=tmp, XDG_DATA_HOME=str(root/'data'), XDG_CONFIG_HOME=str(root/'config'), XDG_RUNTIME_DIR=str(runtime))
        def cli(*params):
            cp = subprocess.run([binaries/'mnemos', '--passphrase-stdin', *params], input=secret, env=env, capture_output=True, timeout=20, check=True)
            return json.loads(cp.stdout)
        cli('init')
        cli('project', 'Synthetic project')
        address = runtime / 'mnemos/service.sock'
        process = None
        def start():
            nonlocal process
            process = subprocess.Popen([binaries/'mnemos-service', '--idle-seconds', '180', '--backup-dir', snapshots, '--backup-every', '60'], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE)
            for _ in range(100):
                if process.poll() is not None:
                    raise RuntimeError('Service did not start')
                if address.exists():
                    return
                time.sleep(.05)
            raise RuntimeError('Service socket not ready')
        def request(data):
            body=json.dumps(data).encode()
            with socket.socket(socket.AF_UNIX) as s:
                s.settimeout(10)
                s.connect(str(address))
                s.sendall(struct.pack('=I',len(body))+body)
                def read(n):
                    result=b''
                    while len(result)<n:
                        chunk=s.recv(n-len(result))
                        if not chunk: raise RuntimeError('Truncated service reply')
                        result+=chunk
                    return result
                result=json.loads(read(struct.unpack('=I',read(4))[0]))
                return result
        def okay(data):
            result=request(data)
            assert result['ok'],result
            return result['data']
        scope={'origin':'https://chatgpt.com','account':'a'*64}
        other={'origin':'https://claude.ai','account':'b'*64}
        def auto(op,scope=scope,**fields):
            return {'op':'automation','request':dict(op=op,scope=scope,**fields)}
        timings=[]
        try:
            start()
            assert not request(auto('status'))['ok']
            okay({'op':'unlock','passphrase':secret.decode().strip(),'mode':'review'})
            for scope_value,sources in [(scope,[scope]),(other,[scope])]:
                okay({'op':'automation_configure','grant':dict(scope=scope_value,project=1,mode='automatic',capture=True,extract=True,enabled=True,sources=sources)})
            capture=auto('capture',remote='test',branch='main',title='Synthetic',expected_revision=None,messages=[dict(id='1',role='user',content='My laptop has a fictional 4 GB GPU. جهازي للاختبار',timestamp=123)])
            assert okay(capture)['revision']==1
            assert okay(capture)['duplicate']
            for _ in range(50):
                before=time.perf_counter()
                context=okay(auto('context',scope=other,query='laptop GPU جهازي',budget=300))
                timings.append((time.perf_counter()-before)*1000)
                assert 'fictional' in context['text']
            assert cli('memories')[0]['status']=='stated'
            if args.backup_timer:
                deadline=time.monotonic()+70
                while not list(snapshots.glob('*.snapshot')) and time.monotonic()<deadline:
                    time.sleep(1)
                backup=next(snapshots.glob('*.snapshot'))
                restored=root/'restore.vault'
                cli('--vault',str(restored),'restore',str(backup))
                assert cli('--vault',str(restored),'verify')['ok']
            def cpu_ticks():
                fields=(Path('/proc')/str(process.pid)/'stat').read_text().split()
                return sum(map(int,fields[13:15]))
            idle_start=time.monotonic();ticks_start=cpu_ticks();time.sleep(2)
            idle_cpu=100*(cpu_ticks()-ticks_start)/os.sysconf('SC_CLK_TCK')/(time.monotonic()-idle_start)
            vault_bytes=cli('stats')['bytes']
            status=(Path('/proc')/str(process.pid)/'status').read_text()
            memory=next(line for line in status.splitlines() if line.startswith('VmRSS:'))
            okay({'op':'lock'})
            assert not request(auto('context',query='laptop',budget=100))['ok']
            process.terminate();process.wait(timeout=5)
            assert not address.exists()
            start()
            assert not request(auto('status'))['ok']
            okay({'op':'unlock','passphrase':secret.decode().strip(),'mode':'review'})
            assert okay(auto('status'))['conversations']==1
            okay({'op':'automation_configure','grant':dict(scope=scope,project=1,mode='manual',capture=False,extract=False,enabled=False,sources=[])})
            assert not request(capture)['ok']
            assert okay(auto('context',scope=other,query='laptop',budget=100))['sources']==[]
            print(json.dumps({'integration':'real Unix service and encrypted vault, synthetic conversations','requests':50,'retrieval_ms':{'p50':sorted(timings)[24],'p95':sorted(timings)[47]},'service_memory':memory,'idle_cpu_percent_one_core':round(idle_cpu,3),'idle_sample_seconds':2,'vault_bytes':vault_bytes,'backup_timer':args.backup_timer,'persistence':True,'locked_at_restart':True,'revocation':True},indent=2))
        finally:
            if process is not None and process.poll() is None:
                process.terminate();process.wait(timeout=5)

if __name__=='__main__':
    main()
