from previews import *
import struct,io
def compact(p):
    with Image.open(p) as im:
        im.thumbnail((320,320),Image.Resampling.LANCZOS)
        buf=io.BytesIO()
        im.convert('RGB').save(buf,'JPEG',quality=73,optimize=True)
        return buf.getvalue()
def export():
    load()
    rows=index()
    dest=RELEASE/'时光相册-离线预览.sgalbum'
    payload=bytearray()
    for i,row in enumerate(rows):
        blob=compact(app.thumbnail(row['id'],row['version']))
        row['offset']=len(payload)
        row['bytes']=len(blob)
        payload.extend(blob)
    meta=json.dumps(rows,separators=(',',':'),ensure_ascii=False).encode()
    tmp=dest.with_suffix('.part')
    with tmp.open('wb') as f:
        f.write(b'SGALBUM1'+struct.pack('>I',len(meta))+meta)
        f.write(payload)
    os.replace(tmp,dest)
    print(len(rows),dest.stat().st_size)
if __name__=='__main__':export()
