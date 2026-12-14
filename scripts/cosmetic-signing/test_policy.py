from pathlib import Path
import copy,json,unittest
from policy import assess
def enc(x):return json.dumps(x).encode()
class Policy(unittest.TestCase):
    def setUp(self):
        historical=Path(__file__).with_name('historical-command.txt').read_text(encoding='utf-8')
        self.args=historical.strip().split()[1:]
        self.before={'productName':'Heman Whisper','identifier':'com.hadhwaryu.hemanwhisper','bundle':{'windows':{'signCommand':'trusted-signing-cli '+' '.join(self.args)},'macOS':{'signingIdentity':'-'}}}
        self.after=copy.deepcopy(self.before)
        self.cmd={'cmd':'trusted-signing-cli','args':self.args[:-2]+['Heman Whisper','%1']}
        self.after['bundle']['windows']['signCommand']=self.cmd
    def result(self):return assess(enc(self.before),enc(self.after))
    def test_label(self):self.assertTrue(self.result()['configuration_only_label'])
    def test_all_other_arguments(self):
        for i in range(len(self.args)):
            with self.subTest(i=i):
                orig=self.cmd['args'][i]
                self.cmd['args'][i]='changed'
                self.assertFalse(self.result()['configuration_only_label'])
                self.cmd['args'][i]=orig
    def test_extra_field(self):
        self.cmd['env']={}
        self.assertFalse(self.result()['configuration_only_label'])
    def test_executable(self):
        self.cmd['cmd']='other'
        self.assertFalse(self.result()['configuration_only_label'])
    def test_nested(self):
        self.after['bundle']['macOS']['signingIdentity']='other'
        self.assertTrue(self.result()['description_only'])
        self.assertFalse(self.result()['configuration_only_label'])
    def test_missing_flag(self):
        self.cmd['args'].pop()
        self.assertFalse(self.result()['description_only'])
    def test_wrong_product(self):
        for value in (self.before,self.after):value['identifier']='other'
        self.assertFalse(self.result()['configuration_only_label'])
    def test_invalid_valid_shape(self):
        raw=enc(self.before)
        for bad,reason in [
            (b'{"productName":"ignored",'+raw[1:], 'duplicate configuration key'),
            (b'{"extra":NaN,'+raw[1:], 'unsupported numeric value'),
            (raw+b' '*262144,'invalid configuration size'),
        ]:
            with self.assertRaisesRegex(ValueError,reason):
                assess(bad,enc(self.after))

    def test_malformed(self):
        for bad in (b'{"a":1,"a":2}',b'{"a":NaN}',b'{}',b'x'*1000000,b'[]'):
            with self.assertRaises(ValueError):assess(bad,enc(self.after))
    def test_type_change(self):
        self.before['feature']=True
        self.after['feature']=1
        self.assertFalse(self.result()['configuration_only_label'])

class Commits(unittest.TestCase):
    def test_missing_object_offline(self):
        from unittest.mock import patch
        import subprocess
        from policy import inspect
        missing=subprocess.CalledProcessError(128, 'git')
        with patch('policy.subprocess.run',side_effect=missing) as run:
            with self.assertRaises(subprocess.CalledProcessError):
                inspect('a'*40,'b'*40)
            run.assert_called_once()
            env=run.call_args.kwargs.get('env',{})
            self.assertEqual(env.get('GIT_ALLOW_PROTOCOL'),'')
            self.assertEqual(env.get('GIT_NO_LAZY_FETCH'),'1')

    def test_git(self):
        import os
        from unittest.mock import patch

        # Isolate the entire fixture, including inspect() and its CLI child.
        clean = {key: value for key, value in os.environ.items()
                 if not key.startswith('GIT_')}
        clean.update(GIT_CONFIG_NOSYSTEM='1', GIT_CONFIG_GLOBAL=os.devnull)
        with patch.dict(os.environ, clean, clear=True):
            self._exercise_git()

    def _exercise_git(self):
        from pathlib import Path
        from policy import inspect,CONFIG
        import tempfile,os,subprocess
        cwd=Path.cwd()
        script=Path(__file__).resolve().with_name('policy.py')
        with tempfile.TemporaryDirectory() as temp:
            try:
                os.chdir(temp)
                def git(*args):
                    return subprocess.check_output(['/usr/bin/git','-c','user.name=Test','-c',
                      'user.email=test@example.invalid','-c','core.hooksPath=/dev/null',
                      '-c','commit.gpgsign=false',*args],timeout=10).decode().strip()
                git('init','-q')
                sample=Policy()
                sample.setUp()
                p=Path(CONFIG)
                p.parent.mkdir()
                def commit(content):
                    p.write_bytes(enc(content))
                    git('add','.')
                    git('commit','-qm','fixture')
                    return git('rev-parse','HEAD')
                base=commit(sample.before)
                label=commit(sample.after)
                self.assertTrue(inspect(base,label)['standalone_candidate'])
                for name,oid in [('old',base),('new',label)]:
                    git('-c','tag.gpgSign=false','tag','-a',name,'-m','fixture',oid)
                    tag=git('rev-parse','refs/tags/'+name)
                    with self.assertRaisesRegex(ValueError,'commit object required'):
                        inspect(tag,label) if oid==base else inspect(base,tag)
                Path('extra.txt').write_text('change')
                mixed=commit(sample.after)
                self.assertFalse(inspect(base,mixed)['standalone_candidate'])
                with self.assertRaises(ValueError):inspect(mixed,base)
                import sys
                result=subprocess.run([sys.executable,'-IBS',script,base,mixed],capture_output=True,timeout=10)
                self.assertEqual(result.returncode,2)
                self.assertFalse(json.loads(result.stdout)['standalone_candidate'])
                p.chmod(0o755)
                git('update-index','--chmod=+x',CONFIG)
                git('commit','-qm','mode')
                with self.assertRaises(ValueError):inspect(base,git('rev-parse','HEAD'))
            finally:
                os.chdir(cwd)

    def test_fixture_leaves_inherited_index_untouched(self):
        import os
        import tempfile
        from pathlib import Path
        from unittest.mock import patch

        with tempfile.TemporaryDirectory() as outside:
            index = Path(outside) / 'external-index'
            with patch.dict(os.environ, {'GIT_INDEX_FILE': str(index)}):
                self.test_git()
            self.assertFalse(index.exists())
