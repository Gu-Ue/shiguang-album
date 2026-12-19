"""Use temporary files only. Run as a standalone script on Windows."""
if __name__=="__main__":
    import cross_review as c,tempfile,hashlib,json,time
    from pathlib import Path
    with tempfile.TemporaryDirectory() as d:
     base=Path(d).resolve();dest=base/'usb';dest.mkdir();trash=base/'data'/'回收站';trash.mkdir(parents=True)
     c.disk.locate=lambda:dest
     c.disk.device=lambda p:None
     c.disk.STATE=base
     journal=[]
     for i in range(4):
      rid=f'{i:032x}';folder=trash/rid;folder.mkdir()
      p=dest/f'{i}.jpg';p.write_bytes(('sample'+str(i)).encode())
      original=folder/'原文件';original.write_bytes(p.read_bytes())
      entry=dict(id=f'{i:024x}',name=p.name,path=p.name,size=original.stat().st_size,mtime=original.stat().st_mtime,deletedAt='2025-01-01 00:00:00',multiRoot=True,trashId=rid)
      (folder/'记录.json').write_text(json.dumps(entry),'utf8')
      journal.append(json.dumps([p.name,c.disk.digest(p)]))
     (base/'传输记录.jsonl').write_text('\n'.join(journal),'utf8')
     scan=c.handle(trash,dict(action='scan'))
     assert len(scan['items'])==4
     keys=[row['key'] for row in scan['items']][:3]
     body=dict(action='remove',keys=keys)
     try:c.handle(trash,body);raise AssertionError()
     except ValueError:pass
     assert len(list(dest.iterdir()))==4
     (dest/'1.jpg').write_bytes(b'changed')
     c.tr.forget(trash,f'{2:032x}')
     body['confirm']='USB_PERMANENT'
     try:c.handle(trash,body);raise AssertionError()
     except c.fv.Conflict as e:assert '升级' in str(e)
     body['versions']={row['key']:row['version'] for row in scan['items']}
     try:c.handle(trash,body);raise AssertionError()
     except c.fv.Conflict as e:assert len(e.result['conflicts'])==2 and not e.result['completed']
     assert len(list(dest.iterdir()))==4
     def fresh():
      items=c.handle(trash,dict(action='scan'))['items']
      body.update(keys=[r['key'] for r in items],versions={r['key']:r['version'] for r in items})
     fresh()
     from unittest.mock import patch
     mark=next(c.tr.marker_dir(trash).glob('*.'+f'{0:032x}'+'.skip'))
     saved=mark.read_bytes()
     mark.write_text('{}','utf8')
     try:c.handle(trash,body);raise AssertionError()
     except c.fv.Conflict as e:assert len(e.result['conflicts'])==1 and not e.result['completed']
     assert len(list(dest.iterdir()))==4
     mark.write_bytes(saved)
     fresh()
     original=c.fv.Pin.pending_delete
     def interrupted(pin,pending):
      if pending and pin.key==body['keys'][1]:raise OSError()
      original(pin,pending)
     with patch.object(c.fv.Pin,'pending_delete',interrupted):
      try:c.handle(trash,body);raise AssertionError()
      except c.fv.Conflict as e:assert not e.result['completed']
     assert len(list(dest.iterdir()))==4
     fresh()
     print(c.handle(trash,body)['message'])
     assert sorted(x.name for x in dest.iterdir())==['1.jpg']  # a fresh scan backfills the still-present third trash record
     try:c.handle(trash,body);raise AssertionError()
     except ValueError:pass
     print('PASS')
