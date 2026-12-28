"""Generate conservative document hints locally. No OCR or identity data is stored."""
from previews import app,load,index
import json,sqlite3,time,os,re
from pathlib import Path

DEST=app.DATA/'证件保护.json'
def hints():
    if not DEST.is_file():return {}
    return json.loads(DEST.read_text('utf8'))

def generate():
    load()
    vs=app.visual_search
    engine=vs.Search()
    engine.update(app.ROOT,app.INDEX.values())
    for i in range(180):
        if engine.status.get('error'):raise RuntimeError(engine.status)
        if engine.status['done']+engine.status['failed']==len(engine.keys):break
        time.sleep(.4)
    import numpy as np
    with sqlite3.connect(vs.DB) as db:
        data=[(engine.keys[p][0],np.frombuffer(v,dtype='f')) for p,s,t,v in db.execute('select * from photos') if p in engine.keys and engine.keys[p][1:]==(s,t)]
    matrix=np.stack([v for k,v in data])
    labels=['中华人民共和国居民身份证正面和背面','带人像和姓名的身份证照片','中国护照个人信息页','学生证校园卡','驾驶证行驶证','银行卡正面','毕业证书学位证书','红色印章的资格证书','一寸白底蓝底个人证件照','户口簿户籍信息','准考证','电子身份证件截图','社保卡医保卡','手持身份证照片']
    selected=set()
    for label in labels:
        ids=engine.tokenizer.encode(label).ids
        q=engine.infer(np.zeros((1,3,224,224),dtype='f'),ids,'text_embeds')[0]
        scores=matrix@q
        # Include close matches and a small review set for each category.
        idx=np.argsort(-scores)
        # Same six mandatory candidates and strict cutoff, evaluated once per prompt.
        cutoff=scores.mean()+3.65*scores.std() if len(idx)>6 else None
        use=[j for n,j in enumerate(idx[:65]) if n<6 or scores[j]>cutoff]
        print(label,len(use),round(float(scores[idx[0]]),3),flush=True)
        selected.update(data[j][0] for j in use)
    checked={k for k,v in data}
    tags={r['tag']:int(r['id'] in selected or bool(re.search('证件|身份证|护照|驾驶证|学生证|银行卡|毕业证|医保卡|户口|准考证|passport|idcard',r['album']+'/'+r['name'],re.I))) for r in index() if r['id'] in checked}
    previous=hints()
    tags.update({k:v for k,v in previous.items() if k in tags})
    temp=DEST.with_suffix('.tmp')
    temp.write_text(json.dumps(tags),encoding='utf8')
    os.replace(temp,DEST)
    print('checked',len(tags),'review',sum(tags.values()))
if __name__=='__main__':generate()
