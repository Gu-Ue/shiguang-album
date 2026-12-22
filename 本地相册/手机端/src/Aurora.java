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
  star.moveTo(0,-7);star.quadTo(1,-1,7,0);star.quadTo(1,1,0,7);
  star.quadTo(-1,1,-7,0);star.quadTo(-1,-1,0,-7);star.close();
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
   pulse.setDuration(490);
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
  icon.animate().scaleX(1f).scaleY(1f).setInterpolator(new android.view.animation.OvershootInterpolator(1.55f)).setDuration(210).start();
 }
}
