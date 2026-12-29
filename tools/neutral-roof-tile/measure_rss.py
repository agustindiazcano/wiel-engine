"""Repeat fresh Blender geometry-only processes; OS peak RSS includes whole Blender."""
import subprocess,sys,json,pathlib,statistics
P=pathlib.Path(__file__).resolve().parent
records=[]
for arm in ('linked','unique','unique','linked','linked','unique'):
 subprocess.run([sys.executable,str(P/'run.py'),arm,'geometry'],check=True)
 j=json.loads((P/f'{arm}-geometry-process.json').read_text());g=json.loads((P/f'{arm}-geometry.json').read_text())
 records.append({'arm':arm,'peak_rss_kib':j['peak_rss_kib'],'prestage_rss_bytes':g['process_rss_bytes_before_stage'],'elapsed_s':j['elapsed_s']})
out={'records':records,'median_peak_rss_kib':{a:statistics.median(r['peak_rss_kib'] for r in records if r['arm']==a) for a in ('linked','unique')},'scope':'Whole fresh Blender process peak RSS, geometry-only scene assembly; small difference susceptible to allocator/system noise. Not GPU memory or render time.'}
(P/'rss-repeats.json').write_text(json.dumps(out,indent=2));print(out)
