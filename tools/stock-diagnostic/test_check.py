import unittest,subprocess as sp,tempfile
from pathlib import Path
from unittest.mock import patch
import harmony_check as h

class Checks(unittest.TestCase):
    def setUp(self):
        tmp=tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.k=Path(tmp.name)/"fake key"
        self.t=Path(tmp.name)/"fake hosts"
        for p in (self.k,self.t):p.write_text("fixture")
    def check(self,ip="192.168.50.10"):
        return h.diagnose(ip,self.k,self.t)
    @patch("subprocess.run")
    def test_preflight(self,run):
        for ip in ["8.8.8.8","127.0.0.1","10.0.0.1;echo","::1",""]:
            self.assertFalse(self.check(ip)[1])
        self.k.unlink()
        self.t.unlink()
        self.assertEqual(len(self.check()[0]),2)
        run.assert_not_called()
    @patch("subprocess.run")
    def test_ssh(self,run):
        for err in ["Host key verification failed","REMOTE HOST IDENTIFICATION HAS CHANGED","Permission denied","Connection reset","Connection refused","invalid format","timed out","other"]:
            run.return_value=sp.CompletedProcess([],255,b"private",err.encode()+b" private")
            rows,ok=self.check()
            self.assertFalse(ok)
            self.assertNotIn("private",str(rows))
        args=run.call_args.args[0]
        for opt in ["BatchMode=yes","StrictHostKeyChecking=yes","UpdateHostKeys=no","IdentityAgent=none","sh -s"]:
            self.assertIn(opt,args)
        self.assertEqual(run.call_args.kwargs["input"],h.PROGRAM)
        self.assertNotIn(b"192.168",h.PROGRAM)
    @patch("subprocess.run")
    def test_timeout(self,run):
        run.side_effect=sp.TimeoutExpired([],65,output=b"HNG1\nresidue helper\nsecret\n")
        rows,ok=self.check()
        self.assertFalse(ok)
        self.assertIn("helper",str(rows))
        self.assertNotIn("secret",str(rows))
    def test_redaction(self):
        rows,ok=h.parse(b"secret\nHNG1\nresidue secret\ncmd.tar secret\ncache.path.shape 9/secret\ntar.path.null 127!\nHNG_END\n")
        self.assertFalse(ok)
        self.assertNotIn("secret",str(rows))
        self.assertIn("127!",str(rows))
    def test_mutations(self):
        for word in [b"rm",b"mkdir",b"chmod",b"rmdir",b"reboot",b"mount",b"touch",b"sed",b"eval"]:
            for line in h.PROGRAM.splitlines():
                if word in line.split():
                    self.assertIn(b"command -v ",line)
        for redir in h.PROGRAM.split(b">")[1:]:
            self.assertTrue(redir.startswith((b"&1",b"/dev/null")))
    def test_stock_fixture(self):
        values={k:"0" for k in h.KEYS}
        values["residue"]="entry"
        values["cmd.rmdir"]="127"
        for k in values:
            if k.startswith("null."):values[k]="skip/1536"
            if k.startswith("tar.") and k.endswith(".null"):values[k]="0!"
            if k.endswith(".shape"):values[k]="0/bad"
            if k.endswith(".full"):values[k]="127!"
        def report():
            return h.parse(("HNG1\n"+"".join(k+" "+v+"\n" for k,v in values.items())+"HNG_END\n").encode())
        rows,ok=report()
        self.assertTrue(ok)
        self.assertIn("skip/1536",str(rows))
        self.assertIn("127!/0/bad",str(rows))
        self.assertIn("Unavailable or unchecked rmdir",rows)
        del values["data.path.shape"]
        self.assertFalse(report()[1])
    def test_shell(self):
        shell=Path(r"C:\Program Files\Git\bin\bash.exe")
        if not shell.exists():self.skipTest("Git Bash unavailable")
        program=h.PROGRAM.replace(b"cache",b"bin").replace(b"data",b"usr")
        # Simulate two directories and missing stat, without querying any Hub.
        program=program.replace(b"echo HNG1",b"echo HNG1\nstat() { echo secret >&2; return 127; }")
        r=sp.run([str(shell),"--noprofile","--norc","-s"],input=program,capture_output=True,timeout=45)
        self.assertEqual(r.returncode,0,r.stderr[:200])
        self.assertIn(b"bin.path.full 127!",r.stdout)
        self.assertIn(b"HNG_END",r.stdout)
        self.assertNotIn(b"secret",r.stdout)
if __name__=="__main__":unittest.main()
