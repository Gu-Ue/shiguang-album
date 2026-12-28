package org.shiguang.album;

import android.graphics.*;
import android.view.*;
import android.animation.ValueAnimator;
import android.animation.Animator;
import android.animation.AnimatorListenerAdapter;
import android.widget.*;


/** Short-lived, noninteractive overlays. All coordinates use the host's actual size. */
final class Feedback extends View {
 static final int SCALE=2, THEME=3, BOOK=4;
 final Main m;
 final int kind;
 final ViewGroup host;
 final Paint p=new Paint(Paint.ANTI_ALIAS_FLAG|Paint.FILTER_BITMAP_FLAG);
 final RectF box=new RectF();
 final Path path=new Path();
 final float density;
 Shader pocket;
 float progress,zoom;
 boolean selected;
 String caption="",count="";

 ValueAnimator anim;
 Vault.Item item;
 android.graphics.Bitmap bitmap;
 Feedback(Main main,ViewGroup parent,int type){
  super(main);m=main;host=parent;kind=type;density=getResources().getDisplayMetrics().density;
  setImportantForAccessibility(IMPORTANT_FOR_ACCESSIBILITY_NO);
 }
 static void spark(View button){
  if(!Motion.enabled()||!button.isShown())return;
  android.graphics.drawable.Drawable spark=new android.graphics.drawable.Drawable(){
   final Paint ink=new Paint(Paint.ANTI_ALIAS_FLAG);
   public int getOpacity(){return PixelFormat.TRANSLUCENT;}
   public void setColorFilter(ColorFilter f){}
   public void setAlpha(int a){ink.setAlpha(a);}
   public void draw(Canvas canvas){
    float t=getLevel()/10000f;
    float r=button.getWidth()*(.24f+.20f*t);
    int save=canvas.save();canvas.translate(button.getWidth()*.5f,button.getHeight()*.5f);
    ink.setColor(0xffff7596);ink.setAlpha((int)(255*4*t*(1-t)));
    for(int j=0;j<8;j++){
     canvas.drawCircle(0,r,button.getWidth()*.038f,ink);canvas.rotate(45);
    }
    canvas.restoreToCount(save);
   }
  };
  spark.setBounds(0,0,button.getWidth(),button.getHeight());button.getOverlay().add(spark);
  ValueAnimator v=ValueAnimator.ofInt(0,10000);v.setDuration(220);
  v.addUpdateListener(a->{
   if(!button.isSelected()||!button.isShown()){a.cancel();return;}
   spark.setLevel((int)a.getAnimatedValue());spark.invalidateSelf();
  });
  v.addListener(new AnimatorListenerAdapter(){
   public void onAnimationEnd(Animator a){button.getOverlay().remove(spark);}
  });v.start();
 }
 static void show(Main m,ViewGroup host,int type,boolean selected,String caption,int count,Vault.Item item){
  if(host==null||!host.isAttachedToWindow()||!Motion.enabled())return;
  host.post(()->{
   if(!host.isShown()||host.getWidth()<1||host.getHeight()<1)return;
   if(m.feedback!=null)m.feedback.clear();
   Feedback f=new Feedback(m,host,type);m.feedback=f;
   f.selected=selected;f.caption=caption;f.count=String.valueOf(count);
   f.item=item;
   if(item!=null&&!m.shielded(item)){
    f.bitmap=m.cache.get(item.key());
    if(f.bitmap==null)f.bitmap=m.fallback(item.key());
   }
   f.layout(0,0,host.getWidth(),host.getHeight());host.getOverlay().add(f);
   f.start(type==BOOK?475:310,type==BOOK?580:510);
  });
 }
 static void scale(Main m,float scale){
  ViewGroup host=m.viewerBody;
  if(host==null||!host.isShown()||!Motion.enabled())return;
  Feedback f=m.feedback;
  if(f==null||f.kind!=SCALE||f.host!=host){
   if(f!=null)f.clear();
   f=new Feedback(m,host,SCALE);m.feedback=f;
   f.layout(0,0,host.getWidth(),host.getHeight());host.getOverlay().add(f);
  }
  f.animate().cancel();
  f.zoom=scale;f.caption=Math.round(scale*100)+"%";
  f.setAlpha(1);f.invalidate();
  f.removeCallbacks(f.hide);f.postDelayed(f.hide,660);
 }
 final Runnable hide=()->animate().alpha(0).setDuration(150).withEndAction(this::clear).start();
 void start(int time,int hold){
  anim=ValueAnimator.ofFloat(0,1);anim.setDuration(time);
  anim.addUpdateListener(a->{progress=(float)a.getAnimatedValue();invalidate();});
  anim.addListener(new AnimatorListenerAdapter(){
   public void onAnimationEnd(Animator a){if(m.feedback==Feedback.this)postDelayed(hide,hold);}
  });
  anim.start();
 }
 void clear(){
  if(m.feedback==this)m.feedback=null;
  if(anim!=null)anim.cancel();
  removeCallbacks(hide);animate().cancel();host.getOverlay().remove(this);bitmap=null;
 }
 protected void onDetachedFromWindow(){
  super.onDetachedFromWindow();if(m.feedback==this)m.feedback=null;
  if(anim!=null)anim.cancel();removeCallbacks(hide);bitmap=null;
 }
 void round(Canvas c,float l,float t,float r,float b,float radius,int color){
  box.set(l,t,r,b);p.setColor(color);c.drawRoundRect(box,radius,radius,p);
 }
 void label(Canvas c,String text,float x,float y,int size,int color){
  p.setColor(color);p.setTextSize(size);p.setTextAlign(Paint.Align.CENTER);
  c.drawText(text,x,y-(p.ascent()+p.descent())*.5f,p);
 }
 void panel(Canvas c,float w,float h,int radius){
  round(c,-w-2,-h+2,w+2,h+5,radius+2,0x27000000);
  round(c,-w-1,-h-1,w+1,h+1,radius+1,m.night?0x68ffffff:0x33000000);
  round(c,-w,-h,w,h,radius,m.surface|0xff000000);
 }
 protected void onDraw(Canvas c){
  float w=getWidth()/density,h=getHeight()/density;
  float bottom=m.viewerBottom==null?0:m.viewerBottom.getHeight()/density;
  float y=kind==BOOK?h*.48f:kind==THEME?h*.37f:Math.max(52,h-bottom-46);
  float t=progress;
  int save=c.save();c.scale(density,density);c.translate(w*.5f,y);
  if(kind==BOOK){
   float s=Math.min(1,Math.min((w-22)/320,(h-18)/230));c.scale(s,s);
   book(c,t);
  }else if(kind==SCALE){
   float s=Math.min(1,(w-16)/302);c.scale(s,s);
   panel(c,148,22,22);
   float x=Math.max(0,Math.min(3,zoom<=2?(zoom-1)*2:zoom));
   round(c,-139+x*54,-16,-87+x*54,16,16,(m.green&0xffffff)|0x39000000);
   for(int i=0;i<4;i++)label(c,i==3?"3×":i==2?"2×":i==1?"1.5×":"1×",-113+54*i,0,14,m.fg);
   label(c,caption,109,0,14,m.green);
  }else{
   panel(c,93,33,22);
   float k=selected?t:1-t;
   int sun=Color.rgb((int)(242-95*k),(int)(161+40*k),(int)(28+227*k));
   int a=c.save();c.translate(-57,0);c.rotate(35*k);
   p.setColor(sun);p.setAlpha((int)(255*(1-k)));p.setStrokeWidth(2.2f);
   for(int j=0;j<8;j++){c.drawLine(0,16,0,22-k*5,p);c.rotate(45);}
   c.restoreToCount(a);
   p.setColor(sun);c.drawCircle(-57,0,13,p);
   int clip=c.save();path.rewind();path.addCircle(-57,0,13,Path.Direction.CW);c.clipPath(path);
   p.setColor(m.surface|0xff000000);c.drawCircle(-57+27-20*k,-5,12,p);c.restoreToCount(clip);
   label(c,caption,24,-9,16,m.fg);label(c,"照片保持原色",24,12,12,m.muted);
  }
  c.restoreToCount(save);
 }
 void book(Canvas c,float t){
  panel(c,158,109,24);
  label(c,"加入相册",-103,-84,16,m.fg);
  float arc=(float)Math.sin(Math.PI*t);
  int blue=m.aurora?0xff655ad8:0xff207ebc;
  round(c,31,-16,72,5,9,blue);round(c,31,-7,126,54,10,blue);
  if(t<.98f){
   int s=c.save();c.translate(-88+166*t,24-81*arc);c.rotate(18*arc);
   float r=32-12*t;
   round(c,-r-2,-r-2,r+2,r+2,9,Color.WHITE);
   round(c,-r,-r,r,r,8,m.green);
   if(item!=null&&m.shielded(item)){label(c,"▣",0,0,21,m.accentInk);}
   else if(bitmap!=null&&!bitmap.isRecycled()){
    path.rewind();path.addRoundRect(box,8,8,Path.Direction.CW);c.clipPath(path);
    float z=2*r/Math.min(bitmap.getWidth(),bitmap.getHeight());
    c.scale(z,z);p.setColor(Color.WHITE);c.drawBitmap(bitmap,-bitmap.getWidth()*.5f,-bitmap.getHeight()*.5f,p);
   }else label(c,"▧",0,0,25,m.accentInk);
   c.restoreToCount(s);
  }
  float spread=6*arc;
  if(pocket==null)pocket=new LinearGradient(0,1,0,62,m.aurora?0xffb7b5ff:0xff8ad6ff,m.aurora?0xff5547c0:0xff176cc7,Shader.TileMode.CLAMP);
  float top=1+spread*2;
  round(c,27-spread,top+3,130+spread,65,11,0x30000000);
  p.setShader(pocket);round(c,27-spread,top,130+spread,62,11,Color.WHITE);p.setShader(null);
  p.setStyle(Paint.Style.STROKE);p.setColor(0x75ffffff);p.setStrokeWidth(1);
  c.drawRoundRect(box,11,11,p);p.setStyle(Paint.Style.FILL);
  if(t>.9f){label(c,"+ "+count,78,33,17,Color.WHITE);label(c,"已加入 "+count+" 张",-88,81,14,m.green);}
  label(c,caption,78,81,14,m.fg);
 }
}
