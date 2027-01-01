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
 static void rise(View v,int dy,int ms){
  if(!enabled()||v==null)return;
  v.animate().cancel();v.setTranslationY(dy);v.setAlpha(.62f);
  v.animate().alpha(1).translationY(0).setDuration(ms).setInterpolator(OUT).start();
 }
 static void settle(View v,float scale,int ms){
  if(!enabled()||!v.isShown())return;
  v.animate().cancel();v.setScaleX(scale);v.setScaleY(scale);
  v.animate().scaleX(1).scaleY(1).setDuration(ms).setInterpolator(OUT).start();
 }

 /** The indicator lives behind the existing buttons. It owns no hit area. */
 static final class Dock extends LinearLayout {
  static final int RADIUS=20;
  final GradientDrawable pill;
  final Main owner;
  int hovered=-1;
  final ValueAnimator slide=ValueAnimator.ofFloat(0,1);
  float position=-1,start,stretch;
  int selected;
  Dock(Main m){
   super(m);owner=m;setBaselineAligned(false);setGravity(Gravity.CENTER_VERTICAL);
   pill=m.aurora?Aurora.pill(m.dp(RADIUS)):m.fill(m.pale,RADIUS);
   slide.setDuration(190);slide.setInterpolator(OUT);
   slide.addUpdateListener(a->{
    float f=(float)a.getAnimatedValue();
    position=start+(selected-start)*f;
    stretch=Math.max(0,4*f*(1-f))*.085f;
    if(owner.aurora)contrast(Math.round(position));
    invalidate();
   });
  }
  boolean armed,scrubbing;
  float pressX,pressY;
  int hover=-1;
  final Runnable hold=()->{
   if(armed&&isShown()&&getChildCount()>1){
    long now=android.os.SystemClock.uptimeMillis();
    MotionEvent e=MotionEvent.obtain(now,now,MotionEvent.ACTION_CANCEL,pressX,pressY,0);
    super.dispatchTouchEvent(e);e.recycle();
    scrubbing=true;performHapticFeedback(HapticFeedbackConstants.VIRTUAL_KEY);
    getParent().requestDisallowInterceptTouchEvent(true);track(pressX,pressY);
   }
  };
  void track(float x,float y){
   if(getChildCount()<2)return;
   View first=getChildAt(0);
   float stride=getChildAt(1).getLeft()-first.getLeft();if(stride==0)return;
   float at=Math.max(0,Math.min(getChildCount()-1,(x-first.getLeft()-first.getWidth()*.5f)/stride));
   hover=x>=0&&x<=getWidth()&&y>=-owner.dp(12)&&y<getHeight()+owner.dp(12)?Math.round(at):-1;
   follow(hover<0?selected:at);stretch=hover<0?0:.065f;
   contrast(hover<0?selected:hover);
  }
  @Override public boolean dispatchTouchEvent(MotionEvent e){
   int a=e.getActionMasked();
   if(owner.movement.compact){if(a==MotionEvent.ACTION_DOWN)owner.movement.expandDock();return true;}
   if(a==MotionEvent.ACTION_DOWN){
    armed=getChildCount()>1&&owner.guide==null;
    pressX=e.getX();pressY=e.getY();if(armed)postDelayed(hold,195);
   }
   boolean cancelled=a==MotionEvent.ACTION_CANCEL||e.getPointerCount()!=1;
   if(!scrubbing&&armed&&a==MotionEvent.ACTION_MOVE){
    float dx=Math.abs(e.getX()-pressX),dy=Math.abs(e.getY()-pressY);
    if(dx>owner.dp(9)&&dx>dy){removeCallbacks(hold);hold.run();}
    else if(dy>owner.dp(12)){removeCallbacks(hold);armed=false;}
   }
   if(cancelled||a==MotionEvent.ACTION_UP){removeCallbacks(hold);armed=false;}
   if(!scrubbing)return super.dispatchTouchEvent(e);
   if(!cancelled)track(e.getX(),e.getY());
   if(cancelled||a==MotionEvent.ACTION_UP){
    int target=cancelled?-1:hover;hover=-1;scrubbing=false;
    getParent().requestDisallowInterceptTouchEvent(false);
    contrast(selected);select(selected,false);
    if(target>=0&&target<getChildCount()&&target!=selected)getChildAt(target).performClick();
   }
   return true;
  }
  // During a long slide keep pale glyphs on the moving dark pill only.
  void contrast(int slot){
   if(hovered==slot)return;
   hovered=slot;
   for(int i=0;i<getChildCount();i++){
    LinearLayout item=(LinearLayout)getChildAt(i);
    ((NavIcon)item.getChildAt(0)).highlight(owner,i==slot);
    ((TextView)item.getChildAt(1)).setTextColor(i==slot?(owner.aurora?owner.white:owner.green):owner.muted);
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
   if(!owner.movement.compact&&getChildCount()>1&&position>-.5f){
    View item=getChildAt(0);
    float x=item.getLeft()+(getChildAt(1).getLeft()-item.getLeft())*position;
    int w=item.getWidth(),extra=Math.round(w*stretch);
    pill.setBounds(Math.round(x)-extra,item.getTop(),Math.round(x)+w+extra,item.getBottom());
    pill.draw(c);
   }
   for(int i=0;i<getChildCount();i++){
    View child=getChildAt(i);
    // Keep the icon and label centred together while the highlight moves.
    float k=Math.max(0,1-Math.abs(position-i));
    float z=scrubbing&&enabled()?1-.075f*k:1;
    child.setScaleX(z);child.setScaleY(z);
   }
   super.dispatchDraw(c);
  }
  @Override protected void onDetachedFromWindow(){removeCallbacks(hold);scrubbing=armed=false;if(slide.isStarted())slide.end();super.onDetachedFromWindow();}
 }

 /** Intercept downward pulls at the scroll boundary only. Native clicks,
  * scrolling within the card and system Back keep their original owners. */
 static final class Sheet extends FrameLayout {
  final int slop;
  float x,y,base;
  boolean tracking,drag,closing;
  View card,scroll;
  Runnable dismiss;
  View follow;int limit;
  void progress(){
   if(follow==null||limit<=0||card==null)return;
   float covered=Math.max(0,limit-card.getTop()-card.getTranslationY());
   float scale=Math.max(.16f,1-covered/limit);
   follow.setScaleX(scale);follow.setScaleY(scale);follow.setTranslationY(-limit*(1-scale)*.5f);
  }
  Sheet(Context c){super(c);slop=ViewConfiguration.get(c).getScaledTouchSlop();}
  void open(View card,View scroll,Runnable dismiss,int offset){
   this.card=card;this.scroll=scroll;this.dismiss=dismiss;
   if(!enabled()){setAlpha(1);progress();return;}
   if(follow!=null)card.animate().setUpdateListener(a->progress());
   setAlpha(0);card.setTranslationY(offset);
   animate().alpha(1).setDuration(follow==null?BASE:400).setInterpolator(OUT).start();
   card.animate().translationY(0).setDuration(follow==null?BASE:400).setInterpolator(OUT).start();
  }
  void close(Runnable done){
   if(closing)return;
   closing=true;card.animate().cancel();animate().cancel();
   if(!enabled()||!isAttachedToWindow()){done.run();return;}
   card.animate().translationY(Math.max(card.getHeight(),card.getTranslationY()))
     .setDuration(follow==null?BASE:400).setInterpolator(OUT).start();
   animate().alpha(0).setDuration(follow==null?BASE:400).setInterpolator(OUT).withEndAction(done).start();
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
     card.setTranslationY(base+dy);progress();return true;
    }
   }
   return false;
  }
  @Override public boolean onTouchEvent(MotionEvent e){
   if(closing)return true;
   if(!drag)return super.onTouchEvent(e);
   float dy=Math.max(0,e.getRawY()-y);
   int action=e.getActionMasked();
   if(action==MotionEvent.ACTION_MOVE){card.setTranslationY(base+dy);progress();}
   if(action==MotionEvent.ACTION_UP||action==MotionEvent.ACTION_CANCEL){
    tracking=drag=false;
    if(action==MotionEvent.ACTION_UP&&dy>48*getResources().getDisplayMetrics().density)dismiss.run();
    else if(enabled())card.animate().translationY(0).setDuration(follow==null?BASE:400).setInterpolator(POP).start();
    else {card.setTranslationY(0);progress();}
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
       if(s.shine==null){
        s.shine=new GradientDrawable(GradientDrawable.Orientation.LEFT_RIGHT,new int[]{0,tint,0});
        v.getOverlay().add(s.shine);
       }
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
   GradientDrawable shine;
   boolean ready,swept;
   ValueAnimator fade;
   float phase;
   Cold(View v){
    view=v;key=v.getTag();
   }
   boolean current(){
    return key==view.getTag() && (view instanceof Main.MiniTile?
      ((Main.MiniTile)view).cold==this:((PreviewImage)view).cold==this);
   }
   void loaded(){
    if(!current())return;
    if(phase<=0||!enabled()||!view.isAttachedToWindow()){cancel();return;}
    ready=true;phase=0;
    if(view instanceof PreviewImage){if(shine!=null)view.getOverlay().remove(shine);view.setAlpha(0);}
    fade=ValueAnimator.ofFloat(0,1);fade.setDuration(BASE);fade.setInterpolator(OUT);
    fade.addUpdateListener(a->{
     if(!current())return;
     phase=(float)a.getAnimatedValue();
     if(view instanceof PreviewImage)view.setAlpha(phase);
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
    if(view instanceof PreviewImage){if(shine!=null)view.getOverlay().remove(shine);view.setAlpha(1);((PreviewImage)view).cold=null;}
    else ((Main.MiniTile)view).cold=null;
   }
  }
 }
 static void openField(View view){
  if(!enabled())return;
  view.post(()->{
   if(!view.isShown())return;
   int w=view.getWidth(),h=view.getHeight();if(w<=0||h<=0)return;
   ValueAnimator v=ValueAnimator.ofInt(Math.min(w,Math.round(62*view.getResources().getDisplayMetrics().density)),w);
   v.setDuration(190);v.setInterpolator(OUT);
   v.addUpdateListener(a->{int width=(int)a.getAnimatedValue();view.setClipBounds(width>=w?null:new Rect(w-width,0,w,h));});
   v.start();
  });
 }
 static void capsule(TextView label,String text,int ms){
  int old=label.getWidth();
  label.setText(text);
  if(!enabled()||old<1||!label.isShown())return;
  label.post(()->{
   int w=label.getWidth();
   if(w<2||!label.isShown())return;
   label.animate().cancel();label.setPivotX(0);
   label.setScaleX(Math.min(1.12f,Math.max(.58f,(float)old/w)));
   label.animate().scaleX(1).alpha(1).setDuration(ms).setInterpolator(OUT).start();
  });
 }
 // Use a real transfer counter. Each row represents one batch of at most 32 files.
 static final class Queue extends LinearLayout {
  final Main m;
  final TextView status,albums,previews;
  final ProgressBar progress;
  final LinearLayout steps;
  Queue(Main m){
   super(m);this.m=m;setOrientation(HORIZONTAL);setGravity(Gravity.CENTER_VERTICAL);
   m.pad(this,0,10);setVisibility(GONE);
   progress=new ProgressBar(m,null,android.R.attr.progressBarStyleHorizontal);
   progress.setProgressTintList(android.content.res.ColorStateList.valueOf(m.green));
   progress.setProgressBackgroundTintList(android.content.res.ColorStateList.valueOf((m.fg&0xffffff)|0x22000000));
   addView(progress,new LinearLayout.LayoutParams(0,m.dp(10),1));
   status=m.text("",14,m.green,true);status.setPadding(m.dp(14),0,0,0);addView(status);
   steps=m.row(true);albums=step("相册同步");previews=step("照片预览");reset();
  }
  TextView step(String name){
   LinearLayout row=m.row(false);row.setGravity(Gravity.CENTER_VERTICAL);m.pad(row,4,17);
   row.addView(m.text(name,16,m.fg,false),new LinearLayout.LayoutParams(0,-2,1));
   TextView value=m.text("",14,m.muted,false);row.addView(value);steps.addView(row);
   return value;
  }
  void reset(){setVisibility(GONE);stage("等待连接","等待连接");}
  void stage(String first,String second){
   albums.setText(first);previews.setText(second);
   for(TextView v:new TextView[]{albums,previews})v.setTextColor("进行中".contentEquals(v.getText())?m.green:m.muted);
  }
  void render(int done,int total){
   if(total<=0){setVisibility(GONE);return;}
   int n=Math.max(0,Math.min(done,total));
   setVisibility(VISIBLE);
   progress.setMax(total);progress.setProgress(n,enabled()&&isShown()&&n>0);
   status.setText((n==total?100:Math.min(99,Math.round(n*100f/total)))+"%");
   stage("已完成",n==total?"正在核对":"进行中");
  }
 }
 static final class Playback extends android.graphics.drawable.Drawable {
  final Main host;
  final Paint ink=new Paint(Paint.ANTI_ALIAS_FLAG);
  final Path path=new Path();
  float fraction,k=1;
  boolean active=true;
  ValueAnimator animator;
  Playback(Main m){host=m;setBounds(0,0,m.dp(28),m.dp(28));}
  public int getIntrinsicWidth(){return host.dp(28);}
  public int getIntrinsicHeight(){return host.dp(28);}
  void set(boolean playing,float ratio){
   fraction=Math.min(1,Math.max(0,ratio));
   if(active!=playing){
    active=playing;
    if(animator!=null)animator.cancel();
    if(!enabled())k=playing?1:0;
    else{
     animator=ValueAnimator.ofFloat(k,playing?1:0);animator.setDuration(140);
     animator.addUpdateListener(a->{k=(float)a.getAnimatedValue();invalidateSelf();});animator.start();
    }
   }
   invalidateSelf();
  }
  public void draw(Canvas c){
   Rect box=getBounds();int save=c.save();c.translate(box.left,box.top);c.scale(box.width()/100f,box.height()/100f);
   ink.setColor(host.aurora?Color.WHITE:host.accentInk);ink.setStrokeWidth(6);ink.setStyle(Paint.Style.STROKE);ink.setAlpha(70);
   c.drawCircle(50,50,45,ink);ink.setAlpha(255);c.drawArc(5,5,95,95,-90,fraction*360,false,ink);
   float left=51-5*k,right=51+5*k;
   path.reset();path.moveTo(35,30);path.lineTo(left,39-9*k);path.lineTo(left,61+9*k);path.lineTo(35,70);path.close();
   path.moveTo(right,39-9*k);path.lineTo(68,50-20*k);path.lineTo(68,50+20*k);path.lineTo(right,61+9*k);path.close();
   ink.setStyle(Paint.Style.FILL);c.drawPath(path,ink);c.restoreToCount(save);
  }
  public int getOpacity(){return PixelFormat.TRANSLUCENT;}
  public void setColorFilter(ColorFilter f){}
  public void setAlpha(int a){}
 }
 static void sky(Main m,View root,boolean fromDark,int previousBg){
  if(!enabled()||m.night==fromDark)return;
  android.graphics.drawable.ColorDrawable shade=new android.graphics.drawable.ColorDrawable(previousBg);
  shade.setBounds(0,0,root.getWidth(),root.getHeight());shade.setAlpha(90);
  root.getOverlay().add(shade);
  ValueAnimator fade=ValueAnimator.ofInt(90,0);fade.setDuration(245);
  fade.addUpdateListener(a->shade.setAlpha((int)a.getAnimatedValue()));
  fade.addListener(new android.animation.AnimatorListenerAdapter(){
   public void onAnimationEnd(android.animation.Animator a){root.getOverlay().remove(shade);}
  });
  fade.start();
  Feedback.show(m,m.root,Feedback.THEME,m.night,m.night?"深色模式":"浅色模式",0,null);
 }
 static void filterOut(Main m,ViewGroup grid,java.util.List<Vault.Item> keep){
  if(!enabled()||!grid.isShown())return;
  java.util.HashMap<String,View> visible=new java.util.HashMap<>();collect(grid,visible);
  for(Vault.Item row:keep)if(visible.remove(row.key())!=null&&visible.isEmpty())return;
  int[] xy=new int[2];grid.getLocationInWindow(xy);int left=xy[0],top=xy[1],n=0;
  for(View v:visible.values()){
   Vault.Item row=(Vault.Item)v.getTag();
   if(m.shielded(row)||!v.isShown())continue;
   android.graphics.Bitmap b=m.cache.get(row.key());if(b==null||b.isRecycled())continue;
   v.getLocationInWindow(xy);int x=xy[0]-left,y=xy[1]-top;
   if(y<m.dp(32)||y>=grid.getHeight()||v.getWidth()==0)continue;
   ImageView copy=new Main.Thumbnail(m);copy.setImageBitmap(b);
   copy.setScaleType(m.fitTiles?ImageView.ScaleType.FIT_CENTER:ImageView.ScaleType.CENTER_CROP);
   copy.layout(x,y,x+v.getWidth(),y+v.getHeight());m.guard(copy,row);grid.getOverlay().add(copy);
   copy.animate().scaleX(.92f).scaleY(.92f).alpha(0).setDuration(165).withEndAction(()->{
    grid.getOverlay().remove(copy);m.guard(copy,null);copy.setImageDrawable(null);
   }).start();
   if(++n==12)break;
  }
 }
 static final class Signal extends View {
  final Paint ink=new Paint(Paint.ANTI_ALIAS_FLAG);
  final Main m;int state;long at;
  Signal(Main m){
   super(m);this.m=m;ink.setColor(m.green);ink.setStrokeWidth(2f);ink.setStrokeCap(Paint.Cap.ROUND);
  }
  void stage(int next){state=next;at=android.os.SystemClock.uptimeMillis();invalidate();}
  protected void onDraw(Canvas c){
   c.translate(getWidth()/2f,getHeight()/2f);float d=m.dp(100)/100f;
   c.scale(d,d);ink.setStyle(Paint.Style.STROKE);ink.setAlpha(255);
   c.drawRoundRect(-62,-17,-42,17,4,4,ink);c.drawLine(-54,12,-50,12,ink);
   c.drawRoundRect(32,-15,68,10,3,3,ink);c.drawLine(50,10,50,16,ink);c.drawLine(42,16,58,16,ink);
   ink.setStyle(Paint.Style.FILL);
   float age=(android.os.SystemClock.uptimeMillis()-at)/1000f;
   boolean animate=state==1&&enabled()&&isShown();
   for(int i=0;i<4;i++){
    ink.setAlpha(animate?100+(int)(70*(1+Math.sin(age*7-i))):state==2?220:80);
    c.drawCircle(-23+i*12,0,1.7f,ink);
   }
   if(animate)postInvalidateOnAnimation();
  }
 }
 static final class Task extends Counter{
  static final Pattern UPLOAD=Pattern.compile("^(正在上传|继续上传)(?: · |  )(\\d+)%\\s+(已校验 .+)$");
  final Main m;
  final Paint ink=new Paint(Paint.ANTI_ALIAS_FLAG);
  final RectF ring=new RectF();
  int percent=-1;
  boolean expanded;
  final RectF plateBounds=new RectF(),orbBounds=new RectF();
  final Path path=new Path();
  final ValueAnimator shape=new ValueAnimator();
  final android.graphics.drawable.Drawable normal;
  float fraction;
  String verified="",progressLabel="";
  boolean island(){return percent>=0 && getResources().getConfiguration().fontScale<=1.35f;}
  static float smooth(float t,float a,float b){
   float k=Math.min(1,Math.max(0,(t-a)/(b-a)));return k*k*(3-2*k);
  }
  static float separate(float t){return smooth(t,0,.26f)*(1-smooth(t,.44f,.68f));}
  static float unfold(float t){return smooth(t,.53f,1);}

  Task(Main m){
   super(m);this.m=m;setVisibility(GONE);
   setGravity(Gravity.CENTER_VERTICAL);setEllipsize(android.text.TextUtils.TruncateAt.END);
   setTextSize(14);setTextColor(m.fg);setTypeface(Typeface.DEFAULT_BOLD);
   setElevation(m.dp(6));setMinimumHeight(m.dp(46));
   GradientDrawable plate=m.fill((m.surface&0xffffff)|0xf5000000,23);
   plate.setStroke(Math.max(1,m.dp(1)),m.night?0x36ffffff:0x24092332);
   normal=plate;setBackground(plate);ink.setStrokeCap(Paint.Cap.ROUND);
   shape.setInterpolator(new android.view.animation.LinearInterpolator());
   shape.addUpdateListener(a->{fraction=(float)a.getAnimatedValue();invalidate();});
  }
  void present(String s,boolean more){
   Matcher match=UPLOAD.matcher(s);
   String label=s;
   percent=-1;
   if(match.matches()&&match.group(2).length()<=3){
    percent=Math.min(100,Integer.parseInt(match.group(2)));
    label=match.group(1)+"  "+percent+"%"+(more?"\n"+match.group(3):"");
   }
   if(island()){
    verified=match.group(3);progressLabel=percent+"%";
    if(getBackground()!=null){
     setBackground(null);setElevation(0);fraction=more?1:0;
     setPadding(0,0,0,0);setMinimumWidth(0);setMinimumHeight(0);
    }
    expanded=more;
    if(!label.contentEquals(getText()))setText(label);
    setContentDescription(s+(more?"，点按收起":"，点按展开"));invalidate();return;
   }
   if(getBackground()==null){
    shape.cancel();setBackground(normal);setElevation(m.dp(6));setMinimumHeight(m.dp(46));expanded=!more;
   }
   if(expanded!=more||getVisibility()!=VISIBLE){
    expanded=more;
    setMaxLines(more?5:1);
    setMinimumWidth(m.dp(more?244:166));
    setPadding(m.dp(46),m.dp(more?13:9),m.dp(38),m.dp(more?13:9));
    setLineSpacing(m.dp(more?4:0),1);
   }
   update(label);setContentDescription(s+(more?"，点按收起":"，点按展开"));invalidate();
  }
  void expand(){
   animate().cancel();setTranslationY(0);setAlpha(1);
   if(island()){
    shape.cancel();
    float goal=expanded?1:0;
    if(!enabled()){fraction=goal;invalidate();return;}
    shape.setFloatValues(fraction,goal);
    shape.setDuration(Math.max(1,Math.round(Math.abs(goal-fraction)*(expanded?640:410))));
    shape.start();return;
   }
   if(!enabled())return;
   setScaleX(expanded?.91f:1.04f);setScaleY(.95f);
   animate().scaleX(1).scaleY(1).setDuration(195).setInterpolator(OUT).start();
  }
  void reset(){
   shape.cancel();fraction=0;plateBounds.setEmpty();orbBounds.setEmpty();
   setBackground(normal);setElevation(m.dp(6));setMinimumHeight(m.dp(46));
   animate().cancel();roll.cancel();phase=1;expanded=false;percent=-1;
   setAlpha(1);setScaleX(1);setScaleY(1);setTranslationY(0);setText("");setContentDescription(null);
  }
  @Override protected void onMeasure(int w,int h){
   if(!island()){super.onMeasure(w,h);return;}
   // Allocate the overlay once. Neither animation nor progress moves the grid.
   setMeasuredDimension(resolveSize(Math.min(getMaxWidth(),m.dp(336)),w),resolveSize(m.dp(126),h));
  }
  @Override public boolean onTouchEvent(MotionEvent e){
   if(island() && e.getActionMasked()==MotionEvent.ACTION_DOWN &&
      !plateBounds.contains(e.getX(),e.getY())&&!orbBounds.contains(e.getX(),e.getY()))return false;
   return super.onTouchEvent(e);
  }
  void words(Canvas c,String text,float x,float y,float size,int color,float alpha,float max){
   ink.setStyle(Paint.Style.FILL);ink.setTextAlign(Paint.Align.CENTER);ink.setColor(color);
   ink.setAlpha((int)(255*alpha));ink.setTextSize(size);ink.setTypeface(Typeface.DEFAULT_BOLD);
   float w=ink.measureText(text);if(w>max)ink.setTextSize(size*max/w);
   c.drawText(text,x,y-(ink.ascent()+ink.descent())/2,ink);
  }
  void drawIsland(Canvas c){
   float unit=Math.min(getResources().getDisplayMetrics().density,getWidth()/264f);
   float W=getWidth(),s=separate(fraction),b=unfold(fraction),r=22*unit;
   float w=162*unit+(W-2*unit-162*unit)*b,h=44*unit+80*unit*b;
   float x=W/2-30*unit*s,y=getHeight()-h/2-unit,ox=W/2+(59+31*s)*unit;
   float corner=(22+10*b)*unit;
   plateBounds.set(x-w/2,y-h/2,x+w/2,y+h/2);
   orbBounds.set(ox-r,y-r,ox+r,y+r);
   int bg=m.night?0xff141b21:0xfff7fafc,light=m.night?0xff89e2fd:m.green;
   ink.setStyle(Paint.Style.FILL);ink.setColor(bg);
   // Tangent curves join the capsule and phone, narrowing until they separate.
   if(s>0){
    float edge=plateBounds.right-r,gap=(ox-edge)/unit;
    float band=unit*16*(1-smooth(gap,36,57));
    if(band>0){
     float mid=(edge+ox)/2,dy=r*.83f;
     path.reset();path.moveTo(edge,y-dy);
     path.cubicTo(edge+r,y-dy,mid-unit*6,y-band,mid,y-band);
     path.cubicTo(mid+unit*6,y-band,ox-r,y-dy,ox,y-dy);
     path.lineTo(ox,y+dy);path.cubicTo(ox-r,y+dy,mid+unit*6,y+band,mid,y+band);
     path.cubicTo(mid-unit*6,y+band,edge+r,y+dy,edge,y+dy);path.close();c.drawPath(path,ink);
    }
    c.drawOval(orbBounds,ink);
    float icon=smooth(s,.57f,.98f);
    ink.setStyle(Paint.Style.STROKE);ink.setStrokeWidth(unit*1.8f);ink.setColor(light);ink.setAlpha((int)(255*icon));
    c.drawRoundRect(ox-unit*6,y-unit*10,ox+unit*6,y+unit*10,3*unit,3*unit,ink);
    c.drawLine(ox-unit*1.5f,y+unit*6.5f,ox+unit*1.5f,y+unit*6.5f,ink);
   }else orbBounds.setEmpty();
   ink.setStyle(Paint.Style.FILL);ink.setColor(bg);c.drawRoundRect(plateBounds,corner,corner,ink);
   ink.setStyle(Paint.Style.STROKE);ink.setStrokeWidth(unit);ink.setColor(m.night?0x38ffffff:0x300f2735);
   if(s<.01f)c.drawRoundRect(plateBounds,corner,corner,ink);
   float mini=1-smooth(b,.05f,.4f),more=smooth(b,.58f,.93f);
   if(mini>0){
    ink.setStyle(Paint.Style.FILL);ink.setColor(m.green);ink.setAlpha((int)(255*mini));
    c.drawCircle(x-56*unit,y,4*unit,ink);
    words(c,"手机备份   "+progressLabel,x+8*unit,y,14*unit,m.fg,mini,120*unit);
   }
   if(more>0){
    float dx=w/2-44*unit,top=y-19*unit,left=x-dx+28*unit,right=x+dx-28*unit;
    words(c,"手机",x-dx,top,15*unit,m.fg,more,44*unit);
    words(c,"电脑",x+dx,top,15*unit,m.fg,more,44*unit);
    float p=percent/100f,high=top-52*unit;
    path.reset();path.moveTo(left,top);path.quadTo(x,high,right,top);
    ink.setStyle(Paint.Style.STROKE);ink.setStrokeWidth(unit*1.6f);ink.setColor(m.muted);ink.setAlpha((int)(126*more));
    c.drawPath(path,ink);
    float dot=left+(right-left)*p,dy=top-104*unit*p*(1-p);
    path.reset();path.moveTo(left,top);path.quadTo(left+(x-left)*p,top+(high-top)*p,dot,dy);
    ink.setColor(light);ink.setAlpha((int)(255*more));ink.setStrokeWidth(unit*3);c.drawPath(path,ink);
    ink.setStyle(Paint.Style.FILL);c.drawCircle(dot,dy,5*unit,ink);
    words(c,verified,x-w*.245f,y+26*unit,14*unit,m.muted,more,w*.43f);
    words(c,"上传 "+progressLabel,x+w*.245f,y+26*unit,14*unit,light,more,w*.4f);
   }
  }
  @Override protected void onDetachedFromWindow(){shape.cancel();fraction=expanded?1:0;super.onDetachedFromWindow();}
  @Override protected void onDraw(Canvas c){
   if(island()){drawIsland(c);return;}
   super.onDraw(c);
   float x=m.dp(24),y=getHeight()/2f,r=m.dp(10);
   ink.setColor(m.green);ink.setStrokeWidth(m.dp(2));ink.setStyle(Paint.Style.STROKE);
   ring.set(x-r,y-r,x+r,y+r);
   ink.setAlpha(64);c.drawOval(ring,ink);ink.setAlpha(255);
   if(percent>=0)c.drawArc(ring,-90,3.6f*percent,false,ink);
   else {ink.setStyle(Paint.Style.FILL);c.drawCircle(x,y,m.dp(2),ink);}
   ink.setStyle(Paint.Style.STROKE);ink.setColor(m.muted);
   x=getWidth()-m.dp(21);float dy=m.dp(2)*(expanded?1:-1);
   c.drawLine(x-m.dp(4),y-dy,x,y+dy,ink);c.drawLine(x,y+dy,x+m.dp(4),y-dy,ink);
  }
 }
 static void resetCell(View v){
  v.animate().cancel();v.setScaleX(1);v.setScaleY(1);v.setTranslationX(0);v.setTranslationY(0);
 }
 // Capture only geometry of visible items. No bitmap or copy of the full grid.
 static void collect(ViewGroup parent,java.util.Map<String,View> out){
  for(int j=0;j<parent.getChildCount()&&out.size()<96;j++){
   View v=parent.getChildAt(j);
   if(v.getVisibility()!=View.VISIBLE)continue;
   if(v.getTag() instanceof Vault.Item)out.put(((Vault.Item)v.getTag()).key(),v);
   else if(v instanceof ViewGroup)collect((ViewGroup)v,out);
  }
 }
 // The enclosing FrameLayout clips the list to the viewport. ListView itself
 // normally clips every row to its bounds, even when the row allows overflow.
 private static final java.util.WeakHashMap<ViewGroup,Runnable> pendingClip=new java.util.WeakHashMap<>();
 private static final android.os.Handler clipHandler=new android.os.Handler(android.os.Looper.getMainLooper());
 static void allowOverflow(ViewGroup parent){
  Runnable was=pendingClip.remove(parent);
  if(was!=null)clipHandler.removeCallbacks(was);
  else if(!parent.getClipChildren())return;
  parent.setClipChildren(false);
  Runnable end=()->{parent.setClipChildren(true);pendingClip.remove(parent);};
  pendingClip.put(parent,end);clipHandler.postDelayed(end,260);
 }
 static void reflow(ViewGroup grid){
  if(!enabled()||!grid.isShown())return;
  java.util.HashMap<String,View> tiles=new java.util.HashMap<>();
  java.util.HashMap<String,Rect> before=new java.util.HashMap<>();
  collect(grid,tiles);int[] p=new int[2];
  for(java.util.Map.Entry<String,View> cell:tiles.entrySet()){
   View v=cell.getValue();v.getLocationInWindow(p);
   before.put(cell.getKey(),new Rect(p[0],p[1],p[0]+v.getWidth(),p[1]+v.getHeight()));
  }
  tiles.clear();if(before.isEmpty())return;
  grid.getViewTreeObserver().addOnPreDrawListener(new ViewTreeObserver.OnPreDrawListener(){
   public boolean onPreDraw(){
    grid.getViewTreeObserver().removeOnPreDrawListener(this);
    collect(grid,tiles);
    // Keep the viewport clipped. Only allow moving cells to cross row boundaries.
    allowOverflow(grid);
    for(int j=0;j<grid.getChildCount();j++){
     View row=grid.getChildAt(j);
     if(row instanceof ViewGroup)allowOverflow((ViewGroup)row);
    }
    for(java.util.Map.Entry<String,View> cell:tiles.entrySet()){
     Rect b=before.get(cell.getKey());View v=cell.getValue();
     resetCell(v);
     if(b==null||v.getWidth()<1||v.getHeight()<1)continue;
     v.getLocationInWindow(p);v.setPivotX(0);v.setPivotY(0);
     v.setTranslationX(b.left-p[0]);v.setTranslationY(b.top-p[1]);
     v.setScaleX((float)b.width()/v.getWidth());v.setScaleY((float)b.height()/v.getHeight());
     v.animate().translationX(0).translationY(0).scaleX(1).scaleY(1).setDuration(240).setInterpolator(OUT).start();
    }
    return true;
   }
  });
 }
 static void fitGrid(ViewGroup grid,boolean fit,int accent){
  if(!enabled()||!grid.isShown())return;
  grid.post(()->{
   java.util.HashMap<String,View> tiles=new java.util.HashMap<>();collect(grid,tiles);
   for(View v:tiles.values())if(v instanceof FrameLayout&&((FrameLayout)v).getChildAt(0) instanceof PreviewImage){
    PreviewImage image=(PreviewImage)((FrameLayout)v).getChildAt(0);
    if(image.getForeground()==null)image.morph(fit,accent);
   }
  });
 }
 static final class PreviewImage extends Main.Thumbnail {
  ValueAnimator fitMotion;
  int accent;
  final Paint border=new Paint(Paint.ANTI_ALIAS_FLAG);
  void morph(boolean fit,int ink){
   if(fitMotion!=null)fitMotion.cancel();
   accent=ink;
   fitMotion=ValueAnimator.ofFloat(fit?0:1,fit?1:0);
   fitMotion.setDuration(220);fitMotion.setInterpolator(OUT);
   fitMotion.addUpdateListener(a->invalidate());fitMotion.start();
  }
  @Override protected void drawPhoto(Canvas canvas){
   android.graphics.drawable.Drawable d=getDrawable();
   if(fitMotion==null||!fitMotion.isRunning()||d==null||d.getIntrinsicWidth()<1||d.getIntrinsicHeight()<1){super.drawPhoto(canvas);return;}
   float t=(float)fitMotion.getAnimatedValue(),w=d.getIntrinsicWidth(),h=d.getIntrinsicHeight();
   float a=getWidth()/w,b=getHeight()/h,k=Math.max(a,b)-t*Math.abs(a-b);
   float x=(getWidth()-w*k)*.5f,y=(getHeight()-h*k)*.5f;
   int save=canvas.save();canvas.translate(x,y);canvas.scale(k,k);d.draw(canvas);canvas.restoreToCount(save);
   border.setColor(accent);border.setStrokeWidth(4);
   for(int i=0;i<4;i++){
    int dx=(i&1)==0?1:-1,dy=i<2?1:-1;
    float X=dx>0?Math.max(0,x)+6:getWidth()-Math.max(0,x)-6,Y=dy>0?Math.max(0,y)+6:getHeight()-Math.max(0,y)-6;
    canvas.drawLine(X,Y,X+dx*22,Y,border);canvas.drawLine(X,Y,X,Y+dy*22,border);
   }
  }
  Batch.Cold cold;
  PreviewImage(Context c){super(c);}
  void arrived(Bitmap b){arrived(b,true);}
  void arrived(Bitmap b,boolean stationary){
   if(cold!=null)cold.loaded();
   if(stationary)replaceFixed(b);else setImageBitmap(b);
  }
  @Override protected void onDetachedFromWindow(){if(fitMotion!=null)fitMotion.cancel();if(cold!=null)cold.cancel();super.onDetachedFromWindow();}
 }

 /** The real value is available to accessibility immediately. Only its glyphs
  * roll; the TextView does not measure or lay out on animation frames. */
 static class Counter extends TextView {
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
