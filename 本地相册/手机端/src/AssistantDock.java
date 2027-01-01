package org.shiguang.album;

import android.animation.ValueAnimator;
import android.graphics.*;
import android.os.Build;
import android.view.*;
import android.view.inputmethod.InputMethodManager;
import android.widget.ScrollView;

/** Assistant only. One progress value drives both the navigation rail and composer. */
final class AssistantDock extends View {
 private final Main m;
 private final View window;
 private final Paint ink=new Paint(Paint.ANTI_ALIAS_FLAG);
 private AlbumAssistant page;
 private ValueAnimator motion;
 private boolean reading,typing,manual,low;
 private float fraction,openingFrom;
 private int bar,access;
 private final Runnable idle=()->{reading=false;settle();};

 AssistantDock(Main owner){
  super(owner);m=owner;window=m.getWindow().getDecorView();
  setContentDescription("展开底部导航");setElevation(m.dp(6));
  setOnClickListener(v->{
   if(low){
    m.getSystemService(InputMethodManager.class).hideSoftInputFromWindow(getWindowToken(),0);
    return;
   }
   manual=typing;reading=false;m.handler.removeCallbacks(idle);settle();
  });
  setVisibility(INVISIBLE);
 }
 private boolean current(){
  return m.assistantDock==this&&m.deck.slot==HomeSwipe.AI&&m.deck.detail<0
    &&m.guide==null&&m.filters.getVisibility()==VISIBLE;
 }
 void sync(){
  AlbumAssistant next=current()?m.deck.assistant:null;
  if(page==next)return;
  if(page!=null)reset();
  page=next;
  if(page==null)return;
  access=m.filters.getImportantForAccessibility();
  // A previous timeline may still be finishing its own reveal animation.
  m.movement.expandDock();m.filters.animate().cancel();
  for(int i=0;i<m.filters.getChildCount();i++){
   View child=m.filters.getChildAt(i);child.animate().cancel();child.setAlpha(1);
  }
  drawState(0);
  if(Build.VERSION.SDK_INT>=30){
   new Keyboard(this).install();
  }
 }
 void reset(){
  if(page==null)return;
  stop();m.handler.removeCallbacks(idle);
  reading=typing=manual=low=false;
  if(Build.VERSION.SDK_INT>=30){
   window.setWindowInsetsAnimationCallback(null);window.setOnApplyWindowInsetsListener(null);window.requestApplyInsets();
   m.root.setPadding(0,0,0,0);
  }
  drawState(0);page=null;
 }
 private void stop(){
  if(motion!=null){motion.cancel();motion=null;}
 }
 private void settle(){
  if(page==null)return;
  stop();
  float goal=reading||typing&&!manual?1:0;
  if(goal==fraction)return;
  if(!Motion.enabled()||!isAttachedToWindow()){drawState(goal);return;}
  motion=ValueAnimator.ofFloat(fraction,goal);
  motion.setDuration(Math.max(85,Math.round(210*Math.abs(goal-fraction))));
  motion.setInterpolator(Motion.OUT);
  motion.addUpdateListener(a->drawState((float)a.getAnimatedValue()));
  motion.start();
 }
 private void drawState(float f){
  fraction=f;
  View nav=m.filters;
  nav.setAlpha(1-f);nav.setScaleX(1-.68f*f);nav.setScaleY(f==1?0:1-.72f*f);
  nav.setTranslationY(nav.getHeight()*.32f*f);
  nav.setImportantForAccessibility(f>.5f?IMPORTANT_FOR_ACCESSIBILITY_NO_HIDE_DESCENDANTS:access);
  setAlpha(f);setVisibility(f>0?VISIBLE:INVISIBLE);setClickable(f>.5f);
  page.body.requestLayout();
 }
 @Override protected void onDraw(Canvas canvas){
  ink.setColor(m.fg);ink.setAlpha(isPressed()?200:115);
  float x=getWidth()/2f,y=getHeight()-bar/2f,r=m.dp(2),w=m.dp(21);
  canvas.drawRoundRect(x-w,y-r,x+w,y+r,r,r,ink);
 }
 // On pre-30 devices the system still provides adjustResize.
 int inset(AlbumAssistant a,int w,int h){
  boolean wide=m.compactWindow(w,h);
  float room=wide?Math.max(0f,Math.min(1f,(h-m.dp(120))/(float)m.dp(100))):1f;
  float gap=m.dp(6)*room;
  if(a!=page)return m.dockInset+Math.round(gap);
  low=w>h&&h<m.dp(260);
  if(Build.VERSION.SDK_INT<30){
   boolean open=low||m.dp(getResources().getConfiguration().screenHeightDp)-h>m.dp(90);
   if(open!=typing){typing=open;manual=reading=false;m.handler.removeCallbacks(idle);post(this::settle);}
  }
  // Taper the gap over 100 dp. Changing it pixel for pixel with the IME
  // cancels the keyboard motion and makes the field bounce at the very end.
  float small=wide?m.dp(12)*(1+room):m.dp(30);
  if(Math.round(small)!=bar){bar=Math.round(small);invalidate();}
  if(low&&m.dockInset==0)return Math.round(small+gap);
  int full=m.filters.getMeasuredHeight()+m.dp(m.shortWide()?9:18);
  // Round only the final position, or two rounding boundaries can coincide.
  return Math.round(m.dockInset+gap-fraction*Math.max(0,full-small));
 }
 boolean resizing(){return page!=null&&typing&&fraction<1&&!manual;}
 void keyboard(int height,float progress){
  if(page==null||height==0&&!typing)return;
  if(height==0||!typing){manual=reading=false;m.handler.removeCallbacks(idle);}
  if(!typing)openingFrom=fraction;
  if(height<m.root.getPaddingBottom()||progress>=1)openingFrom=0;
  typing=height>0;
  if(m.root.getPaddingBottom()!=height)m.root.setPadding(0,0,0,height);
  if(!manual){
   float next=typing?openingFrom+(1-openingFrom)*progress:0;
   if(motion!=null||fraction!=next){stop();drawState(next);}
  }
 }

 // DecorView normally consumes IME insets before the content sees them.
 // Let it fit the system bars normally but apply the keyboard once, in sync
 // with its animation instead of jumping to the end position before frame one.
 private static final class Keyboard extends WindowInsetsAnimation.Callback {
  final AssistantDock owner;
  WindowInsetsAnimation active;
  int max;
  Keyboard(AssistantDock d){super(DISPATCH_MODE_CONTINUE_ON_SUBTREE);owner=d;}
  void install(){
   owner.window.setWindowInsetsAnimationCallback(this);
   owner.window.setOnApplyWindowInsetsListener((v,in)->{
    if(active==null)apply(in);
    return v.onApplyWindowInsets(new WindowInsets.Builder(in)
       .setInsets(WindowInsets.Type.ime(),Insets.NONE).setVisible(WindowInsets.Type.ime(),false).build());
   });
   owner.window.requestApplyInsets();
  }
  void apply(WindowInsets in){
   if(in==null)return;
   int base=in.getInsets(WindowInsets.Type.navigationBars()).bottom;
   int h=Math.max(0,in.getInsets(WindowInsets.Type.ime()).bottom-base);
   owner.keyboard(h,active==null||max<=base?1:Math.min(1f,h/(float)(max-base)));
  }
  @Override public void onPrepare(WindowInsetsAnimation anim){
   if((anim.getTypeMask()&WindowInsets.Type.ime())!=0)active=anim;
  }
  @Override public WindowInsetsAnimation.Bounds onStart(WindowInsetsAnimation anim,WindowInsetsAnimation.Bounds bounds){
   if(anim==active)max=bounds.getUpperBound().bottom;
   return bounds;
  }
  @Override public WindowInsets onProgress(WindowInsets in,java.util.List<WindowInsetsAnimation> running){
   if(active!=null)apply(in);
   return in;
  }
  @Override public void onEnd(WindowInsetsAnimation anim){
   if(anim==active){active=null;apply(owner.window.getRootWindowInsets());}
  }
 }

 static final class Conversation extends ScrollView {
  private final AlbumAssistant a;
  private final float density;
  private boolean touching,flinging,follow;
  private float travel;
  private long last;
  Conversation(AlbumAssistant page){
   super(page.m);a=page;density=getResources().getDisplayMetrics().density;
  }
  // Two or more movements accumulating 47 dp over a decaying 100 ms window.
  // Evaluate only displacement consumed by a finger drag. An incoming
  // message, scrollTo, rotation or a fling by itself must never hide the rail.
  @Override public boolean dispatchTouchEvent(MotionEvent e){
   AssistantDock d=a.m.assistantDock;
   int action=e.getActionMasked();
   if(action==MotionEvent.ACTION_DOWN){
    touching=true;flinging=false;travel=0;last=e.getEventTime();
    if(d.page==a&&d.reading)d.m.handler.removeCallbacks(d.idle);
   }
   int y=getScrollY();
   boolean result=super.dispatchTouchEvent(e);
   if(touching&&d.page==a&&!d.typing&&action==MotionEvent.ACTION_MOVE&&e.getPointerCount()==1){
    long dt=e.getEventTime()-last;last=e.getEventTime();
    float delta=Math.abs(getScrollY()-y)/density;
    travel=(dt>170?0:travel*(float)Math.exp(-dt/100f))+Math.min(38f,delta);
    if(travel>=47&&!d.reading){d.reading=true;d.settle();}
   }
   if(action==MotionEvent.ACTION_CANCEL||action==MotionEvent.ACTION_UP){
    touching=false;flinging=action==MotionEvent.ACTION_UP;
    if(d.page==a&&d.reading)d.m.handler.postDelayed(d.idle,1200);
   }
   return result;
  }
  @Override public void computeScroll(){
   int y=getScrollY();super.computeScroll();
   AssistantDock d=a.m.assistantDock;
   if(flinging&&d.page==a&&d.reading&&getScrollY()!=y){
    d.m.handler.removeCallbacks(d.idle);d.m.handler.postDelayed(d.idle,1200);
   }
  }
  @Override protected void onSizeChanged(int w,int h,int oldW,int oldH){
   follow=oldH>0&&!touching&&getScrollY()+oldH>=a.feed.getHeight()-1;
   super.onSizeChanged(w,h,oldW,oldH);
  }
  @Override protected void onLayout(boolean changed,int l,int t,int r,int b){
   super.onLayout(changed,l,t,r,b);
   if(follow){follow=false;scrollTo(0,a.feed.getHeight());}
  }
 }
}
