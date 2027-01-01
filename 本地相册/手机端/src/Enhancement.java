package org.shiguang.album;

import android.app.Dialog;
import android.graphics.*;
import android.graphics.BitmapFactory;
import android.util.Base64;
import android.view.*;
import android.widget.*;
import org.json.JSONObject;
import java.util.UUID;

/** A scoped, resumable phone control. No photographs are uploaded for inference. */
final class Enhancement {
 final Main m;
 final Vault.Item item;
 final Dialog dialog;
 final TextView note;
 final LinearLayout modes,actions;
 final ProgressBar progress;
 final Comparison photo;
 final class Comparison extends ImageView {
  final Paint ink=new Paint(Paint.ANTI_ALIAS_FLAG|Paint.FILTER_BITMAP_FLAG);
  final Rect src=new Rect();final RectF dst=new RectF();
  float split=.5f,down;boolean dragged;
  int tilesDone=-1;
  Comparison(){super(m);}
  @Override protected void onDraw(Canvas c){
   if(pair==null){
    super.onDraw(c);
    if(tilesDone<0||getDrawable()==null||m.shielded(item))return;
    dst.set(getDrawable().getBounds());getImageMatrix().mapRect(dst);
    float w=dst.width()/4,h=dst.height()/4;
    if(w<=0||h<=0)return;
    int save=c.save();c.translate(getPaddingLeft(),getPaddingTop());c.clipRect(dst);
    for(int j=0;j<16;j++){
     float x=dst.left+j%4*w,y=dst.top+j/4*h;
     ink.setColor(j<tilesDone?0x04000000:0x73000000);c.drawRect(x,y,x+w,y+h,ink);
     ink.setStyle(Paint.Style.STROKE);ink.setStrokeWidth(m.dp(1));
     ink.setColor(0x55ffffff);c.drawRect(x,y,x+w,y+h,ink);
     ink.setStyle(Paint.Style.FILL);
    }
    if(tilesDone<16){
     float x=dst.left+tilesDone%4*w,y=dst.top+tilesDone/4*h;
     ink.setStyle(Paint.Style.STROKE);ink.setStrokeWidth(m.dp(2));ink.setColor(m.green);
     c.drawRect(x+1,y+1,x+w-1,y+h-1,ink);ink.setStyle(Paint.Style.FILL);
    }
    c.restoreToCount(save);return;
   }
   int w=pair.getWidth()/2,h=pair.getHeight();
   float z=Math.min((float)getWidth()/w,(float)getHeight()/h);
   float dx=(getWidth()-z*w)/2,dy=(getHeight()-z*h)/2;
   dst.set(dx,dy,dx+z*w,dy+z*h);ink.setColor(Color.WHITE);
   float x=dx+split*w*z;
   for(int k=0;k<2;k++){
    int save=c.save();c.clipRect(k==0?dx:x,dy,k==0?x:dst.right,dst.bottom);
    src.set(k*w,0,(k+1)*w,h);c.drawBitmap(pair,src,dst,ink);c.restoreToCount(save);
   }
   if(split>0&&split<1){
    ink.setStrokeWidth(m.dp(2));c.drawLine(x,dy,x,dst.bottom,ink);
    ink.setColor(0xcf182831);c.drawCircle(x,dst.centerY(),m.dp(19),ink);
    ink.setColor(Color.WHITE);ink.setTextAlign(Paint.Align.CENTER);ink.setTextSize(m.dp(17));
    float y=dst.centerY(),step=m.dp(4);
    ink.setStrokeWidth(m.dp(2));ink.setStrokeCap(android.graphics.Paint.Cap.ROUND);
    for(int dir=-1;dir<=1;dir+=2){
     c.drawLine(x+dir*step,y-step,x+dir*step*2,y,ink);
     c.drawLine(x+dir*step*2,y,x+dir*step,y+step,ink);
    }
   }
  }
  @Override public boolean onTouchEvent(MotionEvent e){
   if(pair==null||dst.width()<=0)return super.onTouchEvent(e);
   switch(e.getActionMasked()){
    case MotionEvent.ACTION_DOWN:down=e.getX();dragged=false;return true;
    case MotionEvent.ACTION_MOVE:
     if(Math.abs(e.getX()-down)>m.dp(4))dragged=true;
     if(dragged){split=Math.max(.02f,Math.min(.98f,(e.getX()-dst.left)/dst.width()));invalidate();}
     return true;
    case MotionEvent.ACTION_UP:if(!dragged)performClick();return true;
    default:return true;
   }
  }
 }
 final String pref;
 String job,mode="strong";
 int generation;
 Bitmap pair;
 boolean pending;
 Enhancement(Main m,Vault.Item item){
  this.m=m;this.item=item;
  pref="enhance."+item.key();
  dialog=new Dialog(m,android.R.style.Theme_Material_NoActionBar);
  LinearLayout page=new LinearLayout(m){
   final ScrollView tools=new ScrollView(m);
   final LinearLayout settings=m.row(true);
   {setOrientation(VERTICAL);tools.addView(settings);}
   @Override protected void onMeasure(int w,int h){
    int width=MeasureSpec.getSize(w);
    boolean wide=m.compactWindow(width,MeasureSpec.getSize(h));
    if(wide&&getOrientation()==VERTICAL){
     // Keep the comparison and its split position live while only the tools scroll.
     removeView(photo);
     while(getChildCount()>0){
      View child=getChildAt(0);removeViewAt(0);settings.addView(child);
     }
     setOrientation(HORIZONTAL);
     m.add(this,photo,0,-1,1,2);addView(tools,new LayoutParams(-2,-1));
    }else if(!wide&&getOrientation()==HORIZONTAL){
     removeView(tools);removeView(photo);setOrientation(VERTICAL);
     while(settings.getChildCount()>0){
      View child=settings.getChildAt(0);settings.removeViewAt(0);addView(child);
     }
     LayoutParams lp=new LayoutParams(-1,0,1);lp.setMargins(m.dp(2),m.dp(2),m.dp(2),m.dp(2));
     addView(photo,3,lp);
    }
    if(wide)tools.getLayoutParams().width=Math.min(m.dp(356),width/2);
    super.onMeasure(w,h);
   }
  };
  m.pageSurface(page);m.pad(page,16,10);
  LinearLayout top=m.row(false);top.setGravity(Gravity.CENTER_VERTICAL);
  m.add(top,m.text("画质增强",22,m.fg,true),0,-2,1,0);
  top.addView(m.headerIcon("close","关闭",dialog::dismiss),m.dp(44),m.dp(46));
  page.addView(top,-1,-2);
  note=m.text("",14,m.muted,false);m.pad(note,2,8);note.setMaxLines(4);
  page.addView(note,-1,-2);
  progress=new ProgressBar(m,null,android.R.attr.progressBarStyleHorizontal);
  progress.setMax(100);progress.setVisibility(View.GONE);
  progress.setProgressTintList(android.content.res.ColorStateList.valueOf(m.green));
  page.addView(progress,-1,m.dp(6));
  photo=new Comparison();photo.setScaleType(ImageView.ScaleType.FIT_CENTER);
  photo.setContentDescription("原图预览");
  m.add(page,photo,-1,0,1,2);
  modes=m.row(false);page.addView(modes,-1,-2);
  actions=m.row(false);page.addView(actions,-1,-2);
  dialog.setContentView(page);
  dialog.setOnDismissListener(d->{generation++;photo.setImageDrawable(null);pair=null;});
 }
 void show(){
  if(item.key().length()!=65||m.vault.token().isEmpty()){
   m.toast("请先连接电脑并更新预览");return;
  }
  dialog.show();
  job=m.vault.pref.getString(pref,"");
  if(!job.isEmpty()){send("status");return;}
  choose();
 }
 void button(LinearLayout row,String name,boolean selected,Runnable run){
  TextView b=m.button(name,selected,run);m.pad(b,2,6);b.setSingleLine();
  b.setAutoSizeTextTypeUniformWithConfiguration(11,15,1,android.util.TypedValue.COMPLEX_UNIT_SP);
  m.add(row,b,0,m.dp(48),1,2);
 }
 void choices(){
  modes.removeAllViews();
  String[] keys={"strong","balanced","archive"},titles={"C 细节加强","B 自然增强","旧照保真"};
  for(int i=0;i<keys.length;i++){
   String k=keys[i];button(modes,titles[i],mode.equals(k),()->{mode=k;choices();});
  }
  note.setText((mode.equals("archive")?"保留轮廓，减轻旧照颗粒。":mode.equals("balanced")?"柔和处理风景和截图。":"加强风景和截图细节。")+"电脑本机处理整图，确认后另存，不改原件。");
 }
 void choose(){
  pending=false;pair=null;job="";m.vault.pref.edit().remove(pref).apply();
  progress.setVisibility(View.GONE);photo.tilesDone=-1;photo.setImageDrawable(null);actions.removeAllViews();choices();
  int g=++generation;
  button(actions,"开始预览",true,()->{
   job=UUID.randomUUID().toString().replace("-","");
   m.vault.pref.edit().putString(pref,job).apply();send("start");
  });
  new Thread(()->{
   try{
    Bitmap original=m.vault.picture(item,false,()->generation==g);
    m.ui(()->{if(dialog.isShowing()&&g==generation)photo.setImageBitmap(original);});
   }catch(Exception ignored){m.ui(()->{
    if(g==generation)note.setText("原图暂不可用，请连接电脑并检查相册版本");
   });}
  }).start();
 }
 void send(String op){
  if(pending||!dialog.isShowing())return;
  pending=true;
  int g=++generation;
  if(!op.equals("status")||actions.getChildCount()==0){
   modes.removeAllViews();actions.removeAllViews();
   note.setText(op.equals("save")?"正在保存到电脑…":op.equals("cancel")?"正在取消…":"正在连接电脑…");
  }
  JSONObject req=AlbumAssistant.obj("action","enhance","op",op,"id",item.id,
    "version",item.key().substring(33),"job",job,"strength",mode);
  new Thread(()->{
   try{
    JSONObject res=new Wireless(m).send(m.vault.address(),"assistant",req);
    Bitmap image=null;
    if(res.has("comparison")){
     byte[] bytes=Base64.decode(res.getString("comparison"),Base64.DEFAULT);
     image=BitmapFactory.decodeByteArray(bytes,0,bytes.length);
     if(image==null||image.getWidth()<2)throw new java.io.IOException();
    }
    Bitmap result=image;
    m.ui(()->{
     if(g!=generation||!dialog.isShowing())return;
     pending=false;receive(res,result);
    });
   }catch(Exception e){
    m.ui(()->{
     if(g!=generation||!dialog.isShowing())return;
     pending=false;actions.removeAllViews();progress.setVisibility(View.GONE);
     note.setText("请在同一局域网内连接电脑，在「连接手机 → Wi-Fi 备份」为本机允许助手。重连只查询进度。");
     button(actions,"重新连接",true,()->send("status"));
    });
   }
  }).start();
 }
 void receive(JSONObject r,Bitmap result){
  String state=r.optString("state");
  actions.removeAllViews();modes.removeAllViews();
  progress.setVisibility(View.GONE);
  if(state.equals("running")){
   JSONObject p=r.optJSONObject("progress");
   int total=p==null?0:p.optInt("total"),pct=total==0?0:Math.min(99,p.optInt("done")*100/total);
   photo.tilesDone=total>0?Math.max(0,(int)Math.min(16L,16L*p.optInt("done")/total)):-1;photo.invalidate();
   progress.setVisibility(View.VISIBLE);progress.setIndeterminate(total==0);progress.setProgress(pct,Motion.enabled()&&total>0);
   note.setText((total==0?"电脑正在处理":pct+"%")+(p!=null&&!p.isNull("eta")?"    约剩 "+Math.max(1,Math.round(p.optDouble("eta")))+" 秒":"    正在估算时间")+"\n关闭后可从同一张照片继续。");
   button(actions,"取消处理",false,()->send("cancel"));
   int g=generation;
   m.handler.postDelayed(()->{if(generation==g&&dialog.isShowing())send("status");},650);
  }else if(state.equals("ready")&&result!=null){
   pair=result;display(true);photo.split=.5f;photo.setContentDescription("拖动分隔线对比");photo.invalidate();
   String method=r.optString("method");
   String label=method.equals("archive")?"旧照保真":method.equals("strong")?"C 细节加强":method.equals("balanced")?"B 自然增强":r.optString("message");
   note.setText(label+"，拖动分隔线或点图切换\n保存完整 2 倍图到电脑，原图保留。增强版未纳入备份。");
   button(actions,"放弃预览",false,()->send("cancel"));
   button(actions,"确认保存到电脑",true,()->send("save"));
  }else if(state.equals("saved")){
   m.vault.pref.edit().remove(pref).apply();
   try{
    item.displayKey=VersionKey.display(item.key(),r.getString("enhanced"));
    if(m.viewer!=null&&m.sequence!=null&&m.sequence.get(m.at)==item){
     m.nextEnhanced=true;m.action.setEnabled(true);m.viewerAction("查看增强版","wand");
     m.enhanceButton.setVisibility(View.GONE);
     m.status.show("增强版已存电脑，更新预览后可见","hintInfo",true);
    }
   }catch(Exception ignored){m.toast("请更新预览查看增强版");}
   dialog.dismiss();
  }else{
   photo.setOnClickListener(null);choose();
   note.setText(r.optString("error",state.equals("cancelled")?"已取消，原图未变":"预览已过期或任务未启动，请刷新后重试"));
  }
 }
 void display(boolean enhanced){
  if(pair==null)return;
  photo.split=enhanced?0:1;
  photo.invalidate();
  photo.setContentDescription(enhanced?"增强版":"普通放大");
  photo.setOnClickListener(v->display(!enhanced));
  modes.removeAllViews();
  button(modes,"普通放大",!enhanced,()->display(false));
  button(modes,"增强版",enhanced,()->display(true));
  button(modes,"对比",false,()->{photo.split=.5f;photo.setContentDescription("拖动分隔线对比");photo.invalidate();});
 }
}
