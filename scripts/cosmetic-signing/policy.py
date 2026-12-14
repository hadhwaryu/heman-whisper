"""Candidate policy for Heman Whisper. No signing, credentials or GitHub writes."""
import hashlib
import json
import os
import re
import subprocess
import sys

CONFIG = 'src-tauri/tauri.conf.json'
PRODUCT = 'Heman Whisper'
TOOL = 'trusted-signing-cli'
PREFIX = ['-e','https://eus.codesigning.azure.net/','-a','CJ-Signing','-c','cjpais-dev','-d']
# Exact historical command, preserved in historical-command.txt for tests.
OLD_SHA256 = 'adbb3bd56b1c8361ea2871de7aa09c40eb802006802d56a44aeb5a28248a7728'
NEW = {'cmd': TOOL, 'args': [*PREFIX,PRODUCT,'%1']}

def require(value, message):
    if not value:
        raise ValueError(message)

def unique(items):
    obj = dict(items)
    require(len(obj)==len(items),'duplicate configuration key')
    return obj

def reject(value):
    raise ValueError('unsupported numeric value')

def parse(raw):
    require(type(raw) is bytes and 0<len(raw)<=262144,'invalid configuration size')
    obj=json.loads(raw.decode('utf-8'),object_pairs_hook=unique,
                   parse_constant=reject,parse_float=reject)
    require(type(obj) is dict and type(obj.get('bundle')) is dict and
            type(obj['bundle'].get('windows')) is dict and
            'signCommand' in obj['bundle']['windows'],'missing signing configuration')
    return obj

def changes(a,b,path=''):
    if type(a) is type(b) is dict:
        for key in sorted(a.keys()|b.keys()):
            child=path+'/'+key.replace('~','~0').replace('/','~1')
            if key not in a or key not in b:
                yield child
            else:
                yield from changes(a[key],b[key],child)
    elif json.dumps(a,sort_keys=True)!=json.dumps(b,sort_keys=True):
        yield path

def assess(before,after):
    old,new=parse(before),parse(after)
    exact=all(x.get('productName')==PRODUCT and
              x.get('identifier')=='com.hadhwaryu.hemanwhisper' for x in (old,new))
    a=old['bundle']['windows'].pop('signCommand')
    b=new['bundle']['windows'].pop('signCommand')
    label=(exact and type(a) is str and b==NEW and
           hashlib.sha256(a.encode('utf-8')).hexdigest()==OLD_SHA256)
    residual=list(changes(old,new))
    return dict(description_only=label,other_configuration_changes=residual,
                configuration_only_label=label and not residual)

def inspect(base,head):
    for oid in (base,head):
        require(re.fullmatch('[a-f0-9]{40}',oid),'full commit SHA required')
    # Older Git versions ignore GIT_NO_LAZY_FETCH. Deny every transport too.
    env=dict(os.environ, GIT_ALLOW_PROTOCOL='', GIT_NO_LAZY_FETCH='1')
    def git(*args):
        return subprocess.run(['/usr/bin/git','--no-replace-objects','--no-optional-locks',*args],
                              env=env,stdout=subprocess.PIPE,check=True,timeout=15).stdout
    for oid in (base,head):
        require(git('cat-file','-t',oid).strip()==b'commit','commit object required')
    require(git('merge-base',base,head).strip().decode()==base,'stale base')
    def config(commit):
        row=git('ls-tree',commit,'--',CONFIG)
        require(row.startswith(b'100644 blob '),'expected regular configuration file')
        obj=commit+':'+CONFIG
        require(int(git('cat-file','-s',obj))<=262144,'oversized configuration')
        return git('cat-file','blob',obj)
    result=assess(config(base),config(head))
    paths=git('diff-tree','-r','--name-only','--no-commit-id','--no-renames','-z',base,head).decode().split('\0')
    require(paths.pop()=='' and CONFIG in paths,'configuration absent from diff')
    return dict(base=base,head=head,tree=git('rev-parse',head+'^{tree}').strip().decode(),
                files=len(paths),**result,standalone_candidate=(
                    result['configuration_only_label'] and paths==[CONFIG]))

if __name__=='__main__':
    report=inspect(*sys.argv[1:])
    print(json.dumps(report,indent=2))
    sys.exit(0 if report['standalone_candidate'] else 2)
