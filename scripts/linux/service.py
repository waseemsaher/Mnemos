"""Install or remove the optional Mnemos systemd user service on Linux."""
import argparse
import os
from pathlib import Path
import stat
import subprocess

MARKER = '# Managed by Mnemos service.py\n'


def directory(path):
    if not path.is_absolute():
        raise ValueError('Use an absolute directory')
    path.mkdir(mode=0o700, parents=True, exist_ok=True)
    meta=path.lstat()
    if not stat.S_ISDIR(meta.st_mode) or meta.st_uid!=os.geteuid() or meta.st_mode&0o022:
        raise ValueError('Expected an owned directory without group or public write access')


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('action',choices=['install','remove','status'])
    parser.add_argument('--binary',type=Path)
    parser.add_argument('--enable',action='store_true',help='Start now and at future logins')
    parser.add_argument('--disable',action='store_true',help='Stop and disable before removal')
    args=parser.parse_args()
    if os.geteuid()==0:
        raise ValueError('Use a regular user, without sudo')
    config=Path(os.environ.get('XDG_CONFIG_HOME',str(Path.home()/'.config')))
    unit=config/'systemd/user/mnemos.service'
    def manager(*params,check=True):
        return subprocess.run(['systemctl','--user',*params],check=check)
    if args.action=='status':
        manager('status','mnemos.service',check=False)
        return
    if args.action=='install':
        if args.binary is None:
            raise ValueError('Pass --binary with the compiled mnemos-service executable')
        binary=args.binary.absolute()
        meta=binary.lstat()
        if not stat.S_ISREG(meta.st_mode) or meta.st_uid!=os.geteuid() or meta.st_mode&0o022 or not os.access(binary,os.X_OK):
            raise ValueError('Use an owned executable without writable group/public permissions')
        if any(c in str(binary) for c in '\n\r%'):
            raise ValueError('Unsupported executable path')
        directory(config);directory(config/'systemd');directory(unit.parent)
        quoted=str(binary).replace('\\','\\\\').replace('"','\\"')
        body=MARKER+f'''[Unit]
Description=Mnemos encrypted local memory service
Documentation=https://github.com/waseemsaher/Mnemos

[Service]
Type=simple
ExecStart="{quoted}"
Restart=on-failure
RestartSec=5
UMask=0077
NoNewPrivileges=true
ProtectSystem=strict
ReadWritePaths=%h %t
PrivateTmp=true
RestrictAddressFamilies=AF_UNIX
TimeoutStopSec=10

[Install]
WantedBy=default.target
'''
        fd=os.open(unit,os.O_WRONLY|os.O_CREAT|os.O_EXCL,0o600)
        with os.fdopen(fd,'w') as stream:
            stream.write(body)
        if args.enable:
            manager('daemon-reload');manager('enable','--now','mnemos.service')
        print('Installed the Mnemos user service definition. It starts locked.')
        if not args.enable:
            print('Start explicitly with systemctl --user daemon-reload and systemctl --user enable --now mnemos.service')
    else:
        if not unit.exists():
            print('No Mnemos service definition exists here.')
            return
        if unit.is_symlink() or not unit.read_text().startswith(MARKER):
            raise ValueError('Refusing to remove an unrecognized service definition')
        if not args.disable:
            raise ValueError('Use remove --disable to stop the service before removing its definition')
        manager('disable','--now','mnemos.service')
        unit.unlink();manager('daemon-reload')
        print('Removed the service definition. Vaults, backups and browser registration remain.')


if __name__=='__main__':
    try:
        main()
    except (OSError,ValueError,subprocess.CalledProcessError) as error:
        raise SystemExit(str(error)) from None
