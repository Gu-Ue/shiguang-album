"""Offline photo day labels. Keep only administrative names, never write coordinates."""
from pathlib import Path
import math,zipfile,json,struct,re,hashlib,threading,os,time
from functools import lru_cache
from PIL import Image

BASE=Path(__file__).resolve().parent
DB=BASE/'数据'/'地点'
STORE=DB/'相册地点.json'
def tag(item):
    return item.get("stableTag") or hashlib.sha256(f"{item['id']}:{item['mtime']}:{item['size']}".encode()).hexdigest()[:32]

def coordinates(p,video):
    if not video:
        with Image.open(p) as im:
            gps=im.getexif().get_ifd(34853)
            if not gps:return
            def dms(part):
                return sum(float(a)/scale for a,scale in zip(part,[1,60,3600]))
            return dms(gps[4])*(-1 if gps[3] in ('W',b'W') else 1),dms(gps[2])*(-1 if gps[1] in ('S',b'S') else 1)
    if p.suffix.lower() not in ['.mp4','.mov','.m4v','.3gp','.3gpp','.3g2','.3gp2','.3gpp2']:return
    with p.open('rb') as f:
        end=p.stat().st_size
        while f.tell()+8<=end:
            pos=f.tell()
            n,atom=struct.unpack('>I4s',f.read(8))
            if n==1:n=struct.unpack('>Q',f.read(8))[0]
            if n<8 or pos+n>end:break
            if atom==b'moov':
                data=f.read(min(pos+n-f.tell(),16777216))
                if b'\xa9xyz' in data or b'location.ISO6709' in data:
                    m=re.search(rb'([+-]\d{2}\.\d{3,})([+-]\d{3}\.\d{3,})(?:[+-][\d.]+)?/',data)
                    if m:return float(m[2]),float(m[1])
                break
            f.seek(pos+n)
def project(lon,lat):
    # WGS84 to the GCJ-02 coordinates used by the offline boundaries.
    x,y=lon-105,lat-35
    def wave(v,n):return math.sin(v*math.pi*n)
    d=(20*wave(x,6)+20*wave(x,2))*2/3
    a=-100+2*x+3*y+.2*y*y+.1*x*y+.2*math.sqrt(abs(x))+d+(20*wave(y,1)+40*wave(y,1/3)+160*wave(y,1/12)+320*wave(y,1/30))*2/3
    b=300+x+2*y+.1*x*x+.1*x*y+.1*math.sqrt(abs(x))+d+(20*wave(x,1)+40*wave(x,1/3)+150*wave(x,1/12)+300*wave(x,1/30))*2/3
    r=math.radians(lat);t=1-.00669342162296594323*math.sin(r)**2
    return lon+math.degrees(b*math.sqrt(t)/6378245/math.cos(r)),lat+math.degrees(a*t**1.5/6335547.961124)
def inside(x,y,points):
    hit=False
    a,b=points[-1]
    for c,d in points:
        if (b>y)!=(d>y) and x<(c-a)*(y-b)/(d-b)+a:hit=not hit
        a,b=c,d
    return hit
def lookup(x,y,features):
    for l,b,r,t,rings,prop in features:
        if l<=x<=r and b<=y<=t and inside(x,y,rings[0]) and not any(inside(x,y,h) for h in rings[1:]):return prop

@lru_cache(maxsize=24)
def features(key):
    records=[]
    if key=='world':
        records=[]
        for f in json.loads((DB/'world.json').read_text('utf8'))['features']:
            g=f['geometry'];name=f['properties'].get('NAME_ZH')
            if not name or name=='中国':continue
            for rings in ([g['coordinates']] if g['type']=='Polygon' else g['coordinates']):
                xs,ys=zip(*rings[0])
                records.append((min(xs),min(ys),max(xs),max(ys),rings,name))
        return records
    with zipfile.ZipFile(DB/'地区.zip') as z:
        path='china-geojson-offline-main/data/'+key+'.json'
        if path not in z.namelist():return []
        for item in json.loads(z.read(path))['features']:
            prop=item['properties'];g=item['geometry']
            if not g or not prop.get('name'):continue
            if g['type']=='Polygon':polys=[g['coordinates']]
            elif g['type']=='MultiPolygon':polys=g['coordinates']
            else:continue
            for rings in polys:
                xs,ys=zip(*rings[0])
                records.append((min(xs),min(ys),max(xs),max(ys),rings,prop))
    return sorted(records,key=lambda r:-(r[2]-r[0])*(r[3]-r[1]))
def locate(x,y):
    if not (72<x<138 and 0<y<56):return ''
    a,b=project(x,y)
    prov=lookup(a,b,features('100000_full'))
    if not prov:return ''
    city=lookup(a,b,features(str(prov['adcode'])))
    if not city:return prov['name']
    if city['level']=='district':return prov['name']+' '+city['name']
    dist=lookup(a,b,features('cities/'+str(city['adcode'])))
    return city['name']+(' '+dist['name'] if dist and dist['name']!=city['name'] else '')
def read():
    try:return json.loads(STORE.read_text('utf8'))
    except (ValueError,OSError):return {}
def build(root,items):
    known=read();labels={};gps=0;foreign=0
    for it in items:
        k=tag(it)
        if k in known:labels[k]=known[k];continue
        label=''
        try:
            xy=coordinates(root/it['path'],it['video'])
            if xy and all(math.isfinite(n) for n in xy) and any(xy):
                gps+=1
                label=locate(*xy) or lookup(*xy,features('world')) or ''
                if not label:foreign+=1
        except Exception:pass
        labels[k]=label
    if known==labels:return
    DB.mkdir(exist_ok=True)
    tmp=STORE.with_suffix('.'+str(os.getpid())+'.part')
    tmp.write_text(json.dumps(labels,ensure_ascii=False),encoding='utf8')
    os.replace(tmp,STORE)
    if __name__=='__main__':print('gps',gps,'unknown',foreign,'mapped',sum(bool(x) for x in labels.values()),'regions',len(set(labels.values()))-1,flush=True)
    features.cache_clear()
if __name__=='__main__':
    build(BASE.parent,json.loads((BASE/'数据'/'索引.json').read_text('utf8')).values())

