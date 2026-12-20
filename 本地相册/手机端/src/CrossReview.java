package org.shiguang.album;
import android.app.*;
import android.os.Build;
import android.provider.MediaStore;
import android.net.Uri;
import java.util.*;
import java.io.*;
import org.json.*;

final class CrossReview {
 final Main m;
 final Space s;
 final String prefix;
 final List<Space.Entry> choices=new ArrayList<>();
 final Set<Uri> picked=new LinkedHashSet<>();
 JSONObject rows;
 String version;
 long generation;
 int protectedCount,unread;
 CrossReview(Main owner,String id){m=owner;s=new Space(m);prefix="sync/"+id+"/";}
 JSONObject request(String action)throws Exception{
  m.vault.usb.set(true);
  try{return new JSONObject(new String(m.vault.get(prefix+action,4000000),"UTF-8"));}
  finally{m.vault.usb.remove();}
 }
 void finish(String status){
  m.busy=false;m.note("");
  m.jobs.execute(()->{try{request(status);}catch(Exception ignored){}});
 }
 boolean safe(Space.Entry a)throws Exception{
  if(a.favorite||m.vault.pref.getBoolean("folder."+a.folder,false)||m.vault.pref.getBoolean("ext."+a.ext,false))return false;
  JSONArray group=rows.getJSONArray(a.hash);
  for(int i=0;i<group.length();i++){
   JSONObject item=group.getJSONObject(i);
   String tag=item.getString("tag");
   if(m.protectedFavorite(tag)||m.vault.pref.getBoolean("keep."+tag,false))return false;
   if(!a.video){
    int flag=m.docs.optInt(tag,item.optInt("doc",-1));
    if(flag<0||flag!=0&&!m.vault.pref.getBoolean("ordinary."+tag,false))return false;
   }
  }
  for(Vault.Item x:m.vault.list)if(x.size==a.size&&(m.kept(x)||m.favorite(x)))return false;
  return true;
 }
 boolean current(){return m.allowed()&&generation==MediaStore.getGeneration(m,"external_primary");}
 void start(){
  m.busy=true;m.note("正在核对电脑删除记录…");
  m.jobs.execute(()->{
   try{
    if(Build.VERSION.SDK_INT<30||!m.allowed())throw new IOException("请先在释放空间中授权读取原件");
    JSONObject snapshot=request("review-v2");rows=snapshot.getJSONObject("rows");version=snapshot.getString("version");
    HashSet<Long> sizes=new HashSet<>();
    for(Iterator<String> it=rows.keys();it.hasNext();)sizes.add(rows.getJSONArray(it.next()).getJSONObject(0).getLong("size"));
    generation=MediaStore.getGeneration(m,"external_primary");
    s.scan(MediaStore.Images.Media.getContentUri("external_primary"),false);
    s.scan(MediaStore.Video.Media.getContentUri("external_primary"),true);
    for(Space.Entry a:s.entries)if(sizes.contains(a.size)){
     try{a.hash=s.fingerprint(a);}catch(Exception e){unread++;continue;}
     if(!rows.has(a.hash))continue;
     if(!safe(a)){protectedCount++;continue;}
     choices.add(a);
    }
    if(!current())throw new IOException("手机内容已变化，请重试");
    m.ui(()->show());
   }catch(Exception e){m.ui(()->{finish("cancel");m.toast("无法核对，未删除。"+m.reason(e));});}
  });
 }
 // Some system themes give multi-choice rows a fixed height. Keep
 // Android's check state and event listeners, but let the path wrap.
 static void fitReviewRows(android.widget.ListView list){
  list.setOnHierarchyChangeListener(new android.view.ViewGroup.OnHierarchyChangeListener(){
   public void onChildViewRemoved(android.view.View parent,android.view.View row){}
   public void onChildViewAdded(android.view.View parent,android.view.View row){
    if(!(row instanceof android.widget.TextView))return;
    android.widget.TextView text=(android.widget.TextView)row;
    text.setSingleLine(false);
    text.setEllipsize(null);
    text.setMinHeight(Math.round(52*text.getResources().getDisplayMetrics().density));
    text.getLayoutParams().height=android.view.ViewGroup.LayoutParams.WRAP_CONTENT;
    int gap=Math.round(9*text.getResources().getDisplayMetrics().density);
    text.setPaddingRelative(gap*2,gap,gap*2,gap);
   }
  });
 }
 void show(){
  m.note("");
  if(!m.foreground){finish("cancel");return;}
  String title="手机匹配 "+choices.size()+" 项 · 保护 "+protectedCount+" 项";
  if(unread>0)title+=" · 未核实 "+unread+" 项";
  String[] labels=new String[choices.size()];
  for(int i=0;i<labels.length;i++){
   Space.Entry a=choices.get(i);labels[i]=a.name+"\n"+a.folder;
  }
  AlertDialog.Builder b=new AlertDialog.Builder(m).setTitle(title).setNegativeButton("取消",(d,i)->finish("cancel")).setOnCancelListener(d->finish("cancel"));
  if(labels.length==0)b.setMessage("没有可移入手机回收站的文件。");
  else b.setMultiChoiceItems(labels,null,(d,i,on)->{
   Uri uri=choices.get(i).uri;if(on)picked.add(uri);else picked.remove(uri);
   ((AlertDialog)d).getButton(-1).setEnabled(!picked.isEmpty()&&picked.size()<=1000);
  }).setPositiveButton("核对并移入回收站",(d,i)->verify());
  AlertDialog dialog=b.show();
  if(labels.length>0){
   fitReviewRows(dialog.getListView());
   dialog.getButton(-1).setEnabled(false);
   dialog.getListView().setOnItemLongClickListener((l,v,i,id)->{
    android.widget.ImageView image=new android.widget.ImageView(m);
    image.setAdjustViewBounds(true);
    new AlertDialog.Builder(m).setTitle(choices.get(i).name).setView(image).setNegativeButton("返回",null).show();
    m.jobs.execute(()->{try{
     android.graphics.Bitmap bmp=m.getContentResolver().loadThumbnail(choices.get(i).uri,new android.util.Size(800,800),null);
     m.ui(()->image.setImageBitmap(bmp));
    }catch(Exception ignored){m.ui(()->m.toast("预览不可用"));}});
    return true;
   });
   m.toast("长按可预览。仅勾选确实不再需要的原件，每次最多 1000 项。");
  }
 }
 void verify(){
  m.note("正在复核所选原件…");
  m.jobs.execute(()->{
   try{
    VersionKey.check(picked.size(),picked.size(),current());
    int verified=0;
    for(Space.Entry a:choices)if(picked.contains(a.uri)){
     try{if(safe(a)&&a.hash.equals(s.fingerprint(a)))verified++;}
     catch(Exception unavailable){}
    }
    VersionKey.check(picked.size(),verified,current());
    VersionKey.check(picked.size(),verified,request("check/"+version).getBoolean("ok")&&current());
    m.ui(()->{
     try{
      if(!m.foreground||!current())throw new IOException();
      PendingIntent pi=MediaStore.createTrashRequest(m.getContentResolver(),new ArrayList<>(picked),true);
      m.startIntentSenderForResult(pi.getIntentSender(),84,null,0,0,0);
      finish("submitted");
     }catch(Exception e){finish("cancel");m.toast("无法提交，请重新检查");}
    });
   }catch(Exception e){m.ui(()->{finish("cancel");m.toast("整批未提交，请刷新后重新选择。"+m.reason(e));});}
  });
 }
}
