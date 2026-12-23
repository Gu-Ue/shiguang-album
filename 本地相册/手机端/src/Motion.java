package org.shiguang.album;

import android.animation.ValueAnimator;
import android.content.Context;
import android.graphics.*;
import android.graphics.drawable.GradientDrawable;
import android.text.SpannableString;
import android.text.style.ReplacementSpan;
import android.view.*;
import android.widget.*;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import android.view.animation.DecelerateInterpolator;
import android.view.animation.OvershootInterpolator;

/** Shared timing in milliseconds. Geometry and colours belong to the current skin. */
final class Motion {
 static final int FAST=120, BASE=200, SLOW=320;
 static final DecelerateInterpolator OUT=new DecelerateInterpolator();
 static final OvershootInterpolator POP=new OvershootInterpolator(1.1f);
 static final boolean ENABLED=true;
 static boolean enabled(){return ENABLED && ValueAnimator.areAnimatorsEnabled();}
 private Motion(){}

 /** The indicator lives behind the existing buttons. It owns no hit area. */
 static final class Dock extends LinearLayout {
  final GradientDrawable pill;
  final Main owner;
  int hovered=-1;
  final ValueAnimator slide=ValueAnimator.ofFloat(0,1);
  float position=-1,start,stretch;
  int selected;
  Dock(Main m){
   super(m);owner=m;setBaselineAligned(false);setGravity(Gravity.CENTER_VERTICAL);
   pill=m.aurora?Aurora.pill(m.dp(21)):m.fill(m.pale,22);
   slide.setDuration(BASE);slide.setInterpolator(POP);
   slide.addUpdateListener(a->{
    float f=(float)a.getAnimatedValue();
    position=start+(selected-start)*f;
    stretch=Math.max(0,4*f*(1-f))*.085f;
    if(owner.aurora)contrast(Math.round(position));
    invalidate();
   });
  }
  // During a long slide keep pale glyphs on the moving dark pill only.
  void contrast(int slot){
   if(hovered==slot)return;
   hovered=slot;
   for(int i=0;i<getChildCount();i++){
    LinearLayout item=(LinearLayout)getChildAt(i);
    ((NavIcon)item.getChildAt(0)).highlight(owner,i==slot);
    ((TextView)item.getChildAt(1)).setTextColor(i==slot?owner.white:owner.muted);
   }
  }
  void follow(float value){
   if(slide.isStarted())slide.cancel();
   position=value;stretch=0;
   if(owner.aurora)contrast(Math.round(value));
   invalidate();
  }
  void select(int target,boolean initial){
   if(!initial&&selected==target&&position==target&&!slide.isRunning())return;
   slide.cancel();selected=target;hovered=-1;
   if(initial||!enabled()||!isAttachedToWindow()||getWidth()==0){
    position=target;stretch=0;invalidate();return;
   }
   start=position;slide.start();
  }
  @Override protected void dispatchDraw(Canvas c){
   if(getChildCount()>1&&position>-.5f){
    View item=getChildAt(0);
    float x=item.getLeft()+(getChildAt(1).getLeft()-item.getLeft())*position;
    int w=item.getWidth(),extra=Math.round(w*stretch);
    pill.setBounds(Math.round(x)-extra,item.getTop(),Math.round(x)+w+extra,item.getBottom());
    pill.draw(c);
   }
   super.dispatchDraw(c);
  }
  @Override protected void onDetachedFromWindow(){if(slide.isStarted())slide.end();super.onDetachedFromWindow();}
 }

 /** Intercept downward pulls at the scroll boundary only. Native clicks,
  * scrolling within the card and system Back keep their original owners. */
 static final class Sheet extends FrameLayout {
  final int slop;
  float x,y,base;
  boolean tracking,drag,closing;
  View card,scroll;
  Runnable dismiss;
  Sheet(Context c){super(c);slop=ViewConfiguration.get(c).getScaledTouchSlop();}
  void open(View card,View scroll,Runnable dismiss,int offset){
   this.card=card;this.scroll=scroll;this.dismiss=dismiss;
   if(!enabled())return;
   setAlpha(0);card.setTranslationY(offset);
   animate().alpha(1).setDuration(BASE).setInterpolator(OUT).start();
   card.animate().translationY(0).setDuration(BASE).setInterpolator(OUT).start();
  }
  void close(Runnable done){
   if(closing)return;
   closing=true;card.animate().cancel();animate().cancel();
   if(!enabled()||!isAttachedToWindow()){done.run();return;}
   card.animate().translationY(Math.max(card.getHeight(),card.getTranslationY()))
     .setDuration(BASE).setInterpolator(OUT).start();
   animate().alpha(0).setDuration(BASE).setInterpolator(OUT).withEndAction(done).start();
  }
  @Override public boolean onInterceptTouchEvent(MotionEvent e){
   if(closing)return true;
   if(card==null)return false;
   int action=e.getActionMasked();
   if(action==MotionEvent.ACTION_DOWN){
    drag=false;x=e.getRawX();y=e.getRawY();
    tracking=e.getY()>=card.getY()&&e.getX()>=card.getX()&&e.getX()<card.getX()+card.getWidth()
      &&!scroll.canScrollVertically(-1);
   }else if(action==MotionEvent.ACTION_MOVE&&tracking){
    float dy=e.getRawY()-y;
    if(dy< -slop||Math.abs(e.getRawX()-x)>slop||e.getPointerCount()>1)tracking=false;
    else if(dy>slop){
     card.animate().cancel();animate().cancel();setAlpha(1);
     base=card.getTranslationY();drag=true;
     card.setTranslationY(base+dy);return true;
    }
   }
   return false;
  }
  @Override public boolean onTouchEvent(MotionEvent e){
   if(closing)return true;
   if(!drag)return super.onTouchEvent(e);
   float dy=Math.max(0,e.getRawY()-y);
   int action=e.getActionMasked();
   if(action==MotionEvent.ACTION_MOVE)card.setTranslationY(base+dy);
   if(action==MotionEvent.ACTION_UP||action==MotionEvent.ACTION_CANCEL){
    tracking=drag=false;
    if(action==MotionEvent.ACTION_UP&&dy>48*getResources().getDisplayMetrics().density)dismiss.run();
    else if(enabled())card.animate().translationY(0).setDuration(BASE).setInterpolator(POP).start();
    else card.setTranslationY(0);
   }
   return true;
  }
 }

 /** One bounded clock for the visible cold previews, including the compact
  * canvas strips. A rebind or a warm fallback never starts another fade. */
 static final class Batch {
  final java.util.ArrayList<Cold> slots=new java.util.ArrayList<>(12);
  final ValueAnimator clock=ValueAnimator.ofFloat(0,1);
  final Paint paint=new Paint();
  final Matrix matrix=new Matrix();
  boolean scrolling;
  int tint;
  void scrolling(boolean active){
   scrolling=active;
   if(active)while(!slots.isEmpty())slots.get(slots.size()-1).cancel();
  }
  Batch(){
   clock.setDuration(SLOW);clock.setInterpolator(OUT);
   clock.addUpdateListener(a->{
    float t=(float)a.getAnimatedValue();
    for(int i=slots.size()-1;i>=0;i--){
     Cold s=slots.get(i);
     if(s.ready||s.swept)continue;
     if(!s.current()){slots.remove(i);continue;}
     if(!s.view.isAttachedToWindow()){s.clear();slots.remove(i);continue;}
     s.phase=t;
     if(s.view instanceof ImageView){
      ImageView v=(ImageView)s.view;
      if(t<1){
       float x=(t*1.6f-.3f)*v.getWidth(),k=Math.max(1,v.getWidth()*.3f);
       GradientDrawable g=s.shine;
       g.setBounds(Math.round(x-k),0,Math.round(x+k),v.getHeight());
      }
     }else ((Main.MiniTile)s.view).repaint();
     if(t>=1){s.swept=true;if(s.shine!=null)s.view.getOverlay().remove(s.shine);}
    }
    if(slots.isEmpty()&&t<1)clock.cancel();
   });
  }
  Cold offer(View view,int color){
   if(scrolling||slots.size()>=12||!enabled())return null;
   int hue=(color&0x00ffffff)|0x28000000;
   if(hue!=tint){
    tint=hue;
    paint.setShader(new LinearGradient(-1,0,1,0,new int[]{0,tint,0},null,Shader.TileMode.CLAMP));
   }
   Cold s=new Cold(view);
   slots.add(s);
   if(!clock.isStarted()){
    clock.setStartDelay(FAST);clock.start();
   }
   return s;
  }
  void sweep(Canvas c,float phase,int w,int h){
   float x=(phase*1.6f-.3f)*w,k=Math.max(1,w*.30f);
   matrix.setScale(k,1);matrix.postTranslate(x,0);paint.getShader().setLocalMatrix(matrix);
   c.drawRect(0,0,w,h,paint);
  }
  final class Cold {
   final View view;
   final Object key;
   final GradientDrawable shine;
   boolean ready,swept;
   ValueAnimator fade;
   float phase;
   Cold(View v){
    view=v;key=v.getTag();
    if(v instanceof ImageView){
     shine=new GradientDrawable(GradientDrawable.Orientation.LEFT_RIGHT,new int[]{0,tint,0});
     v.getOverlay().add(shine);
    }else shine=null;
   }
   boolean current(){
    return key==view.getTag() && (view instanceof Main.MiniTile?
      ((Main.MiniTile)view).cold==this:((PreviewImage)view).cold==this);
   }
   void loaded(){
    if(!current())return;
    if(phase<=0||!enabled()||!view.isAttachedToWindow()){cancel();return;}
    ready=true;phase=0;
    if(shine!=null){view.getOverlay().remove(shine);view.setAlpha(0);}
    fade=ValueAnimator.ofFloat(0,1);fade.setDuration(BASE);fade.setInterpolator(OUT);
    fade.addUpdateListener(a->{
     if(!current())return;
     phase=(float)a.getAnimatedValue();
     if(shine!=null)view.setAlpha(phase);
     else ((Main.MiniTile)view).repaint();
     if(phase>=1){slots.remove(this);clear();}
    });
    fade.start();
   }
   void cancel(){
    if(fade!=null)fade.cancel();
    slots.remove(this);clear();if(slots.isEmpty())clock.cancel();
   }
   void clear(){
    if(!current())return;
    if(shine!=null){view.getOverlay().remove(shine);view.setAlpha(1);((PreviewImage)view).cold=null;}
    else ((Main.MiniTile)view).cold=null;
   }
  }
 }
 static final class PreviewImage extends ImageView {
  Batch.Cold cold;
  PreviewImage(Context c){super(c);}
  void arrived(Bitmap b){if(cold!=null)cold.loaded();setImageBitmap(b);}
  @Override protected void onDetachedFromWindow(){if(cold!=null)cold.cancel();super.onDetachedFromWindow();}
 }

 /** The real value is available to accessibility immediately. Only its glyphs
  * roll; the TextView does not measure or lay out on animation frames. */
 static final class Counter extends TextView {
  static final Pattern NUM=Pattern.compile("[0-9]+");
  final ValueAnimator roll=ValueAnimator.ofFloat(0,1);
  float phase=1;
  Counter(Context c){
   super(c);setIncludeFontPadding(false);
   roll.setDuration(FAST);roll.setInterpolator(OUT);
   roll.addUpdateListener(a->{phase=(float)a.getAnimatedValue();invalidate();});
  }
  void update(String next){
   String prev=getText().toString();
   if(prev.equals(next))return;
   boolean canRoll=!roll.isRunning()&&isShown()&&enabled()&&
      NUM.matcher(prev).replaceAll("#").equals(NUM.matcher(next).replaceAll("#"));
   if(!canRoll){roll.cancel();phase=1;setText(next);return;}
   Matcher old=NUM.matcher(prev),now=NUM.matcher(next);
   SpannableString text=new SpannableString(next);
   while(now.find()&&old.find()){
    if(old.group().equals(now.group()))continue;
    text.setSpan(new Digits(old.group()),now.start(),now.end(),SpannableString.SPAN_EXCLUSIVE_EXCLUSIVE);
   }
   if(text.getSpans(0,text.length(),Digits.class).length==0){setText(next);return;}
   phase=0;setText(text);roll.start();
  }
  final class Digits extends ReplacementSpan {
   final String old;
   Digits(String s){old=s;}
   @Override public int getSize(Paint p,CharSequence s,int start,int end,Paint.FontMetricsInt fm){
    return (int)Math.ceil(p.measureText(s,start,end));
   }
   @Override public void draw(Canvas c,CharSequence s,int i,int j,float x,int top,int y,int bottom,Paint p){
    int save=c.save(),alpha=p.getAlpha();
    float h=bottom-top;
    c.clipRect(x,top,x+getSize(p,s,i,j,null),bottom);
    if(phase<1){
     p.setAlpha(Math.round(alpha*(1-phase)));c.drawText(old,x,y-h*phase,p);
    }
    p.setAlpha(Math.round(alpha*phase));c.drawText(s,i,j,x,y+h*(1-phase),p);
    p.setAlpha(alpha);c.restoreToCount(save);
   }
  }
  @Override protected void onDetachedFromWindow(){roll.cancel();phase=1;super.onDetachedFromWindow();}
 }
}
