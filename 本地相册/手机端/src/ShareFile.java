package org.shiguang.album;

import android.content.*;
import android.database.*;
import android.net.Uri;
import android.os.ParcelFileDescriptor;
import android.provider.OpenableColumns;
import java.io.*;
import java.util.UUID;

/** Grants are per-file and read-only. Never expose a gallery path. */
public final class ShareFile extends ContentProvider {
 static final String AUTH="org.shiguang.album.export";
 public boolean onCreate(){return true;}
 private File resolve(Uri uri){
  String name=uri.getLastPathSegment();
  if(!AUTH.equals(uri.getAuthority())||uri.getPathSegments().size()!=1||name==null||!name.matches("[a-f0-9-]{36}\\.(jpg|apk)"))
   throw new IllegalArgumentException();
  File file=new File(name.endsWith(".apk")?AppUpdate.folder(getContext()):new File(getContext().getCacheDir(),"outgoing"),name);
  if(!AppUpdate.fresh(file))throw new IllegalArgumentException();
  return file;
 }
 public String getType(Uri uri){return resolve(uri).getName().endsWith(".apk")?AppUpdate.MIME:"image/jpeg";}
 public Cursor query(Uri uri,String[] columns,String selection,String[] args,String sort){
  File f=resolve(uri);
  MatrixCursor c=new MatrixCursor(new String[]{OpenableColumns.DISPLAY_NAME,OpenableColumns.SIZE});
  c.addRow(new Object[]{f.getName().endsWith(".apk")?"时光相册.apk":"时光分享.jpg",f.length()});return c;
 }
 public ParcelFileDescriptor openFile(Uri uri,String mode)throws FileNotFoundException{
  if(!"r".equals(mode))throw new FileNotFoundException();
  return ParcelFileDescriptor.open(resolve(uri),ParcelFileDescriptor.MODE_READ_ONLY);
 }
 public int delete(Uri u,String s,String[] a){throw new UnsupportedOperationException();}
 public int update(Uri u,ContentValues v,String s,String[] a){throw new UnsupportedOperationException();}
 public Uri insert(Uri u,ContentValues v){throw new UnsupportedOperationException();}
 static void share(Main m,Vault.Item x){
  m.toast("正在从电脑获取去定位副本…");
  m.jobs.execute(()->{
   try{
    File dir=new File(m.getCacheDir(),"outgoing");dir.mkdirs();
    File[] previous=dir.listFiles();
    if(previous!=null)for(File p:previous)if(System.currentTimeMillis()-p.lastModified()>3600000)p.delete();
    File out=new File(dir,UUID.randomUUID()+".jpg");
    byte[] b=m.vault.get("share-image/"+x.key(),20000000);
    if(b.length<3||b[0]!=(byte)255||b[1]!=(byte)216)throw new IOException("导出失败");
    Vault.save(out,b);
    Uri uri=Uri.parse("content://"+AUTH+"/"+out.getName());
    Intent i=new Intent(Intent.ACTION_SEND).setType("image/jpeg").putExtra(Intent.EXTRA_STREAM,uri)
        .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
    i.setClipData(ClipData.newRawUri("时光分享",uri));
    m.ui(()->{try{m.startActivity(Intent.createChooser(i,"分享到微信或其他应用"));}catch(Exception e){m.toast("没有可用的分享应用");}});
   }catch(Exception e){m.ui(()->m.toast("请连接电脑并更新预览后重试"));}
  });
 }
}
