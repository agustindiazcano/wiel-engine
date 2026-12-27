"""Retrieve published CIE reference tables from pinned official location.
Do not redistribute data in this source-only witness; consult publisher terms.
"""
import argparse, hashlib, os, tempfile, urllib.request
from pathlib import Path
from stained_lut import CIE

if __name__=='__main__':
    p=argparse.ArgumentParser();p.add_argument('destination',type=Path);a=p.parse_args();a.destination.mkdir(parents=True,exist_ok=True)
    for filename,(md5,sha) in CIE.items():
        dest=a.destination/filename
        def good(data):return hashlib.md5(data).hexdigest()==md5 and hashlib.sha256(data).hexdigest()==sha
        if dest.is_file() and good(dest.read_bytes()):print(filename,'verified');continue
        with urllib.request.urlopen('https://files.cie.co.at/Publications-datasets/'+filename,timeout=45) as r:
            data=r.read(200000)
        if not good(data):raise ValueError(f'CIE source digest mismatch: {filename}')
        with tempfile.NamedTemporaryFile(dir=a.destination,delete=False) as f:f.write(data);tmp=Path(f.name)
        try:os.replace(tmp,dest)
        finally:tmp.unlink(missing_ok=True)
        print(filename,'verified')
