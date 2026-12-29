import experiment as e
import json
e.levels=e.mip_chain(e.make_tile())
st,arr=e.run(600,360,.018,24,None)
e.save('reference-refined.png',arr[2]);(e.out/'refined.json').write_text(json.dumps(st,indent=2))
print(st)
