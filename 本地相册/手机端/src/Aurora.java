package org.shiguang.album;

import android.animation.ValueAnimator;
import android.content.Context;
import android.content.res.ColorStateList;
import android.graphics.*;
import android.graphics.drawable.*;
import android.view.View;
import android.view.animation.DecelerateInterpolator;

/** One cached ribbon for the bar. A short glint plays on section changes only. */
final class Aurora extends Drawable {
 final Bitmap field;
 private final Paint paint=new Paint(Paint.ANTI_ALIAS_FLAG|Paint.FILTER_BITMAP_FLAG);
 private final RectF rect=new RectF();
 private final Path star=new Path();
 private final boolean dark;
 private final float density;
 private ValueAnimator pulse;
 private float phase=1f;
 Aurora(Context context,boolean night,Bitmap cached){
  dark=night;
  density=context.getResources().getDisplayMetrics().density;
  int id=context.getResources().getIdentifier("aurora","drawable",context.getPackageName());
  field=cached!=null?cached:id==0?null:BitmapFactory.decodeResource(context.getResources(),id);
  trace(star);
 }
 static void trace(Path star){
  star.moveTo(0,-7);star.quadTo(1,-1,7,0);star.quadTo(1,1,0,7);
  star.quadTo(-1,1,-7,0);star.quadTo(-1,-1,0,-7);star.close();
 }
 static void success(View target,int color){
  if(!Motion.enabled()||!target.isShown())return;
  View star=new View(target.getContext()){
   final Path path=new Path();
   final Paint brush=new Paint(Paint.ANTI_ALIAS_FLAG);
   {trace(path);brush.setColor(color);}
   @Override protected void onDraw(Canvas c){
    c.translate(getWidth()*.5f,getHeight()*.5f);
    float k=getResources().getDisplayMetrics().density;c.scale(k,k);
    c.drawPath(path,brush);c.translate(9,-6);c.scale(.45f,.45f);c.drawPath(path,brush);
   }
  };
  if(!(target instanceof android.view.ViewGroup))return;
  android.view.ViewGroup host=(android.view.ViewGroup)target;
  int size=Math.round(32*target.getResources().getDisplayMetrics().density);
  int x=(host.getWidth()-size)/2;star.layout(x,0,x+size,size);
  host.getOverlay().add(star);
  ValueAnimator a=ValueAnimator.ofFloat(0,1);a.setDuration(Motion.SLOW);
  a.addUpdateListener(t->{
   float f=(float)t.getAnimatedValue();
   star.setAlpha((float)Math.sin(Math.PI*f));star.setTranslationX(size*f);
   if(f>=1)host.getOverlay().remove(star);
  });
  a.start();
 }
 static GradientDrawable pill(int radius){
  GradientDrawable g=new GradientDrawable(GradientDrawable.Orientation.TL_BR,new int[]{0xff066fb1,0xff4854d6,0xff953ccc});
  g.setCornerRadius(radius);return g;
 }
 static RippleDrawable button(int radius){
  GradientDrawable mask=new GradientDrawable();mask.setColor(Color.WHITE);mask.setCornerRadius(radius);
  return new RippleDrawable(ColorStateList.valueOf(0x48ffffff),pill(radius),mask);
 }
 void flash(){
  if(!ValueAnimator.areAnimatorsEnabled()||field==null)return;
  if(pulse==null){
   pulse=ValueAnimator.ofFloat(0f,1f);
   pulse.setDuration(Motion.SLOW);
   pulse.setInterpolator(new DecelerateInterpolator());
   pulse.addUpdateListener(a->{phase=(Float)a.getAnimatedValue();invalidateSelf();});
  }
  pulse.start();
 }
 @Override public void draw(Canvas canvas){
  if(field==null)return;
  Rect r=getBounds();
  float h=r.height(),w=r.width();
  paint.setColor(Color.WHITE);
  paint.setAlpha(dark?207:170);
  rect.set(r.left,r.top,r.right,r.bottom);
  canvas.drawBitmap(field,null,rect,paint);
  if(phase<1f){
   float a=(float)Math.sin(phase*Math.PI);
   float x=w*(.27f+phase*.64f),y=h*(.42f+.18f*(float)Math.sin(phase*5.6));
   int save=canvas.save();
   canvas.translate(r.left+x,r.top+y);canvas.scale(density,density);
   paint.setColor(Color.WHITE);paint.setAlpha((int)(a*55));canvas.drawCircle(0,0,13,paint);
   paint.setAlpha((int)(a*250));canvas.drawPath(star,paint);
   canvas.translate(9,-6);canvas.scale(.45f,.45f);canvas.drawPath(star,paint);
   canvas.restoreToCount(save);
  }
 }
 @Override public void setAlpha(int value){}
 @Override public void setColorFilter(ColorFilter filter){paint.setColorFilter(filter);}
 @Override public int getOpacity(){return PixelFormat.TRANSLUCENT;}
 static void pop(View icon){
  if(!icon.isAttachedToWindow()||!ValueAnimator.areAnimatorsEnabled())return;
  icon.animate().cancel();icon.setScaleX(.83f);icon.setScaleY(.83f);
  icon.animate().scaleX(1f).scaleY(1f).setInterpolator(Motion.POP).setDuration(Motion.BASE).start();
 }
}
