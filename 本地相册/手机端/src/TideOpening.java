package org.shiguang.album;

import android.content.Intent;
import android.graphics.*;
import android.os.SystemClock;
import android.view.*;
import android.widget.FrameLayout;
import java.util.ArrayList;

/** One foreground layer in Main. The real grid loads and measures underneath. */
final class TideOpening extends View {
 static final int FINISH_MS=1380, TIMEOUT_MS=5000;
 static final float W=300,H=134,R=23;
 private final Main main;
 private long start=-1;
 private boolean ready,leaving;
 private final Runnable timeout=()->dismiss(false);
 private final Paint paint=new Paint(Paint.ANTI_ALIAS_FLAG|Paint.DITHER_FLAG);
 private final RectF bounds=new RectF(0,0,W,H);
 private final Path frame=new Path(),far=new Path(),sea=new Path(),hill=new Path(),river=new Path();
 private final Path scratch=new Path();
 private final ArrayList<Line> lines=new ArrayList<>();
 private final Shader sky=new LinearGradient(0,0,0,78,new int[]{0xff394fbb,0xff838eec,0xffffae8e,0xffffe2a5},new float[]{0,26/78f,57/78f,1},Shader.TileMode.CLAMP);
 private final Shader glow=new RadialGradient(174,37,60,0x9affd996,0x00ffd996,Shader.TileMode.CLAMP);
 private final Shader wash=new LinearGradient(-1,0,1,0,new int[]{0x00ffffff,0xffffffff,0x00ffffff},null,Shader.TileMode.CLAMP);
 private final Shader sweep=new LinearGradient(-45,0,45,-25,new int[]{0x00ffffff,0x36ffffff,0x00ffffff},null,Shader.TileMode.CLAMP);
 private final Matrix transform=new Matrix();
 private final PorterDuffXfermode mask=new PorterDuffXfermode(PorterDuff.Mode.DST_IN);
 private final Shader sand=gradient(55,82,0xfffff8d6,0xfffdbd87),teal=gradient(49,109,0xff41dfdf,0xff1961c2),
    blue=gradient(58,132,0xff2248b9,0xff141550),water=gradient(73,134,0xfffeffe4,0xff6ee4f0);
 static Shader gradient(float y,float bottom,int a,int b){
  return new LinearGradient(0,y,0,bottom,a,b,Shader.TileMode.CLAMP);
 }
 static boolean launch(Intent intent,boolean restored){
  return !restored && intent!=null && Intent.ACTION_MAIN.equals(intent.getAction()) && Motion.enabled();
 }
 TideOpening(Main m){
  super(m);main=m;m.pageSurface(this);
  setImportantForAccessibility(IMPORTANT_FOR_ACCESSIBILITY_NO);
  setOnClickListener(v->dismiss(false));
  frame.addRoundRect(bounds,R,R,Path.Direction.CW);
  int ink=m.night?0xffbcd9ff:0xff4050a5;
  int cyan=m.night?0xff76ebed:0xff0a839e;
  int gold=m.night?0xffffd494:0xffce6c2d;
  for(int sign:new int[]{-1,1}){
   Path p=new Path();p.moveTo(150,0);p.lineTo(W-R,0);
   p.arcTo(W-2*R,0,W,2*R,-90,90,false);p.lineTo(W,H-R);
   p.arcTo(W-2*R,H-2*R,W,H,0,90,false);p.lineTo(150,H);
   if(sign<0){transform.setScale(-1,1,150,0);p.transform(transform);}
   line(p,-47,500,1.5f,ink);
  }
  for(int i=0;i<3;i++){
   Path p=i==0?far:i==1?sea:hill;p.set(curve(i,0,W));p.lineTo(W,H);p.lineTo(0,H);p.close();
  }
  line(curve(2,0,170.52f),20,320,1.7f,ink);
  line(curve(2,183.56f,W),210,290,1.7f,ink);
  line(curve(1,W,87),80,480,1.65f,cyan);
  line(curve(0,47.2f,163.2f),130,440,1.4f,gold);
  Path sun=new Path();sun.addCircle(174,37,16,Path.Direction.CW);
  line(sun,190,390,1.65f,gold);
  for(int i=0;i<2;i++){
   Path bank=new Path();
   for(int j=0;j<=144;j++){
    float t=j/144f;
    if(j==0)bank.moveTo(stream(t,i),height(t));else bank.lineTo(stream(t,i),height(t));
    float u=i==0?t:1-t;
    if(i==0&&j==0)river.moveTo(stream(u,i),height(u));else river.lineTo(stream(u,i),height(u));
   }
   line(bank,260+60*i,360,1.5f,cyan);
  }
  river.close();
  for(int i=0;i<7;i++){
   double angle=Math.PI*(1+i/6.0);float x=(float)Math.cos(angle),y=(float)Math.sin(angle);
   int len=i%2==0?27:24;
   Path p=new Path();p.moveTo(174+x*21,37+y*21);p.lineTo(174+x*len,37+y*len);
   line(p,390+18*i,160,1.3f,gold);
  }
  paint.setTextAlign(Paint.Align.CENTER);paint.setTextSize(24);paint.setTypeface(Typeface.DEFAULT_BOLD);
  paint.setStrokeCap(Paint.Cap.ROUND);paint.setStrokeJoin(Paint.Join.ROUND);
 }
 static float ease(float n){
  float t=Math.max(0,Math.min(1,n));return t*t*(3-2*t);
 }
 static float ridge(int i,float x){
  if(i==0)return 78-21*ease(x/102)+24*ease((x-102)/114);
  if(i==1)return 91-22*ease(x/192)-29*ease((x-176)/145);
  return 54+47*ease((x+32)/213)+8*ease((x-138)/120)-8*ease((x-244)/70);
 }
 static Path curve(int i,float left,float right){
  Path p=new Path();p.moveTo(left,ridge(i,left));
  for(int j=1;j<=150;j++){float x=left+(right-left)*j/150;p.lineTo(x,ridge(i,x));}
  return p;
 }
 static float height(float t){return ridge(1,163)*(1-t)+H*t;}
 static float stream(float t,int i){
  return 163-26*(float)Math.sin(t*7.4)-44*t*t*t*t*t+(i*2-1)*(1+15*t*t);
 }
 static final class Line{
  final PathMeasure path; final float width;final int color,delay,duration;
  Line(Path p,int d,int len,float w,int c){path=new PathMeasure(p,false);width=w;color=c;delay=d;duration=len;}
 }
 void line(Path p,int d,int len,float w,int color){lines.add(new Line(p,d,len,w,color));}
 private void fill(Canvas c,Path p,Shader shade){
  paint.setShader(shade);c.drawPath(p,paint);paint.setShader(null);
 }
 void color(Canvas c,float reveal,float ms){
  if(reveal<=0)return;
  int save=reveal<1?c.saveLayer(0,0,W,H,null):c.save();
  c.clipPath(frame);
  paint.setStyle(Paint.Style.FILL);paint.setColor(Color.WHITE);
  fill(c,frame,sky);fill(c,frame,glow);
  paint.setColor(0xfffffbde);c.drawCircle(174,37,16,paint);
  paint.setColor(Color.WHITE);fill(c,far,sand);fill(c,sea,teal);fill(c,hill,blue);fill(c,river,water);
  if(ms>930&&ms<1440){
   transform.setTranslate(-120+540*(ms-930)/510,67);sweep.setLocalMatrix(transform);fill(c,frame,sweep);
  }
  if(reveal<1){
   // Expand a soft-edged wash from the sun. Only this small scene uses a layer.
   transform.setScale(174*reveal/Math.max(.001f,1-reveal),1);transform.postTranslate(174,0);wash.setLocalMatrix(transform);
   paint.setShader(wash);paint.setXfermode(mask);paint.setAlpha((int)(255*ease(reveal*2)));
   c.drawRect(bounds,paint);paint.setXfermode(null);paint.setShader(null);paint.setAlpha(255);
  }
  c.restoreToCount(save);
 }
 static float scale(float w,float h,float density){
  return Math.min(density,Math.min(w*.82f/W,h*.78f/204));
 }
 void scene(Canvas c,float ms){
  int save=c.save();float k=scale(getWidth(),getHeight(),getResources().getDisplayMetrics().density);
  c.translate((getWidth()-W*k)/2,getHeight()/2f-92*k);c.scale(k,k);
  float reveal=ease((ms-550)/560),fade=1-ease((ms-650)/430);
  color(c,reveal,ms);
  paint.setStyle(Paint.Style.STROKE);
  if(fade>0)for(Line line:lines){
   float end=ease((ms-line.delay)/line.duration);
   if(end<=0)continue;
   scratch.rewind();line.path.getSegment(0,line.path.getLength()*end,scratch,true);
   paint.setColor(line.color);paint.setAlpha(Math.round(255*fade));paint.setStrokeWidth(line.width);
   c.drawPath(scratch,paint);
  }
  float lift=ease((ms-540)/840);
  float wing=.48f+.18f*(float)Math.sin(lift*Math.PI*2);
  for(int i=0;i<2;i++){
   float phase=ease((ms-310-i*80)/240);if(phase==0)continue;
   float x=(i==0?60:87)+18*lift,y=(i==0?36:26)-5*lift,size=(i==0?10:7);
   paint.setColor(android.graphics.Color.rgb((int)(39+(main.night?149:25)*(1-reveal)),(int)(51+(main.night?166:29)*(1-reveal)),(int)(114+(main.night?141:51)*(1-reveal))));
   paint.setAlpha((int)(255*phase));paint.setStrokeWidth(1.55f);
   scratch.rewind();
   for(int j=0;j<=24;j++){
    float t=j/12f*phase-1,dy=-wing*Math.abs(t)*(2-Math.abs(t))-.08f*t;
    if(j==0)scratch.moveTo(x+t*size,y+dy*size);else scratch.lineTo(x+t*size,y+dy*size);
   }
   c.drawPath(scratch,paint);
  }
  paint.setStyle(Paint.Style.FILL);paint.setColor(main.fg);
  for(int i=0;i<4;i++){
   float phase=ease((ms-220-i*57)/300);paint.setAlpha((int)(255*phase));
   c.drawText("时光相册",i,i+1,150+(i-1.5f)*30,180+7*(1-phase),paint);
  }
  c.restoreToCount(save);
 }
 @Override protected void onAttachedToWindow(){super.onAttachedToWindow();postDelayed(timeout,TIMEOUT_MS);}
 @Override protected void onDetachedFromWindow(){removeCallbacks(timeout);super.onDetachedFromWindow();}
 @Override protected void onDraw(Canvas canvas){
  long now=SystemClock.uptimeMillis();if(start<0)start=now;long ms=now-start;
  scene(canvas,ms);
  if(!leaving){
   if(ms>=FINISH_MS&&ready)post(()->dismiss(true));
   else if(ms<1440)postInvalidateOnAnimation();
  }
 }
 void loaded(){ready=true;invalidate();}
 void dismiss(boolean fade){
  if(leaving&&fade)return;
  leaving=true;removeCallbacks(timeout);animate().cancel();
  if(fade&&Motion.enabled()&&isAttachedToWindow())animate().alpha(0).setDuration(Motion.FAST).withEndAction(this::remove).start();
  else remove();
 }
 void remove(){
  if(main.opening==this)main.opening=null;
  if(getParent() instanceof ViewGroup)((ViewGroup)getParent()).removeView(this);
 }
}
