package org.shiguang.album;
import android.view.*;
import android.graphics.*;
import android.widget.*;
import java.util.*;

/** The overlay never opens an original. Reuse only a currently permitted grid preview. */
final class MonthRail extends View {
 final Main m;
 final ArrayList<Integer> offsets=new ArrayList<>();
 final Paint p=new Paint(Paint.ANTI_ALIAS_FLAG);
 final Tip bubble;
 int index;boolean sliding,scrolling,revealed;
 boolean guiding;
 private final Runnable hide=()->{if(!guiding&&!sliding&&!scrolling)reveal(false);};
 void guide(boolean active){
  if(active==guiding)return;
  guiding=active;m.handler.removeCallbacks(hide);
  if(active||!scrolling&&!sliding)reveal(active);
 }
 MonthRail(Main a,FrameLayout stack){
  super(a);m=a;
  bubble=new Tip();
  FrameLayout.LayoutParams lp=new FrameLayout.LayoutParams(a.dp(112),a.dp(48),Gravity.RIGHT|Gravity.TOP);
  lp.rightMargin=a.dp(30);stack.addView(bubble,lp);
  stack.addView(this,new FrameLayout.LayoutParams(a.dp(35),-1,Gravity.RIGHT));
  setContentDescription("按月份滑动");setFocusable(true);
  setAlpha(0);bubble.setAlpha(0);
 }
 final class Tip extends View {
  final Paint ink=new Paint(Paint.ANTI_ALIAS_FLAG|Paint.FILTER_BITMAP_FLAG);
  final RectF dst=new RectF();final Rect src=new Rect();final Path clip=new Path();
  Tip(){super(MonthRail.this.m);setImportantForAccessibility(IMPORTANT_FOR_ACCESSIBILITY_NO);}
  int selected=-1,cursor,end;
  volatile int generation;
  boolean waiting;
  Vault.Item sample;
  void resetPreview(){
   generation++;removeCallbacks(fetch);waiting=false;sample=null;selected=-1;invalidate();
  }
  Bitmap cached(Vault.Item x){
   if(x==null||m.shielded(x))return null;
   Bitmap b=m.cache.get(x.key());
   if(b==null)b=m.fallback(x.key());
   return b!=null&&!b.isRecycled()?b:null;
  }
  Bitmap preview(){
   if(index<0||index>=offsets.size())return null;
   int first=offsets.get(index);
   if(selected!=index){
    resetPreview();selected=index;cursor=first;
    end=index+1<offsets.size()?offsets.get(index+1):m.shown.size();
   }
   Bitmap ready=cached(sample);
   if(ready!=null)return ready;
   if(sample!=null){sample=null;cursor=first;}
   // Bound UI work even for a month containing thousands of photos.
   for(int i=first;i<Math.min(first+32,end);i++){
    Vault.Item x=m.shown.get(i);ready=cached(x);
    if(ready!=null){sample=x;return ready;}
   }
   if(revealed&&!waiting&&cursor<end){
    waiting=true;postDelayed(fetch,48);
   }
   return null;
  }
  // Debounce scrubbing. Use the existing local preview pool, never originals.
  final Runnable fetch=()->loadNext();
  void loadNext(){
   waiting=false;
   if(!revealed||selected!=index||m.months!=MonthRail.this||m.pausedPreviews||m.images.isShutdown()||cached(sample)!=null)return;
   int stop=Math.min(cursor+64,end);
   while(cursor<stop){
    Vault.Item x=m.shown.get(cursor++);
    if(m.shielded(x))continue;
    if(cached(x)!=null){sample=x;invalidate();return;}
    int ticket=generation;
    waiting=true;
    m.images.execute(()->{
     Bitmap b=ticket==generation?m.vault.tiny(x,false):null;
     m.ui(()->{
      if(ticket!=generation)return;
      waiting=false;
      if(!revealed||selected!=index||m.months!=MonthRail.this)return;
      if(b!=null&&!m.shielded(x)){m.tiles.put(x.key(),b);sample=x;}
      invalidate();
     });
    });
    return;
   }
   if(cursor<end){waiting=true;postOnAnimation(fetch);}
  }
  protected void onDraw(Canvas c){
   if(index>=offsets.size())return;
   int at=offsets.get(index);if(at>=m.shown.size())return;
   Vault.Item item=m.shown.get(at);
   int d=m.dp(6),s=m.dp(36);
   ink.setColor((m.surface&0xffffff)|0xd9000000);c.drawRoundRect(0,0,getWidth(),getHeight(),m.dp(14),m.dp(14),ink);
   dst.set(d,d,d+s,d+s);clip.rewind();clip.addRoundRect(dst,m.dp(10),m.dp(10),Path.Direction.CW);
   Bitmap image=preview();
   if(image!=null&&!image.isRecycled()){
    int w=image.getWidth(),h=image.getHeight(),side=Math.min(w,h);
    src.set((w-side)/2,(h-side)/2,(w+side)/2,(h+side)/2);
    c.save();c.clipPath(clip);ink.setColor(Color.WHITE);c.drawBitmap(image,src,dst,ink);c.restore();
   }else{
    ink.setColor((m.green&0xffffff)|0x33000000);c.drawPath(clip,ink);
    ink.setColor(m.green);ink.setTextSize(m.dp(16));c.drawText("◇",m.dp(16),m.dp(30),ink);
   }
   String label=month(item.date);boolean known=label.length()==7;
   ink.setColor(m.fg);ink.setFakeBoldText(true);ink.setTextSize(m.dp(13));
   c.drawText(known?label.substring(0,4)+" 年":"未知",m.dp(51),m.dp(21),ink);
   ink.setFakeBoldText(false);ink.setTextSize(m.dp(12));ink.setAlpha(220);
   c.drawText(known?label.substring(5)+" 月":"日期",m.dp(51),m.dp(37),ink);
  }
 }
 static String month(String date){return date!=null&&date.length()>=7?date.substring(0,7):"";}
 void reset(){
  bubble.resetPreview();
  m.handler.removeCallbacks(hide);animate().cancel();bubble.animate().cancel();setAlpha(0);bubble.setAlpha(0);
  if(sliding&&getParent()!=null)getParent().requestDisallowInterceptTouchEvent(false);
  sliding=scrolling=revealed=false;index=0;offsets.clear();String prev=null;
  for(int i=0;i<m.shown.size();i++){
   String date=m.shown.get(i).date;
   if(date==null)date="";
   if(prev==null||!date.startsWith(prev)||prev.isEmpty()&&date.length()>=7){offsets.add(i);prev=month(date);}
  }
  setVisibility(m.tab==4||offsets.size()<2?GONE:VISIBLE);invalidate();
 }
 void reveal(boolean show){
  if(show&&(getVisibility()!=VISIBLE||offsets.size()<2))return;
  if(show)position();
  if(revealed==show)return;
  revealed=show;
  if(!show)bubble.resetPreview();
  for(View v:new View[]{this,bubble}){
   v.animate().cancel();v.animate().alpha(show?1f:0f).translationX(show?0:m.dp(7)).setDuration(show?130:220).start();
  }
 }
 void scroll(boolean active){
  scrolling=active;m.handler.removeCallbacks(hide);
  if(active)reveal(true);else if(!sliding)m.handler.postDelayed(hide,950);
 }
 void follow(int first){
  if(sliding||getVisibility()!=VISIBLE)return;
  int at=Collections.binarySearch(offsets,first),next=Math.max(0,at<0?-at-2:at);
  if(index!=next){index=next;position();}
  else if(revealed)bubble.invalidate();
 }
 void position(){
  bubble.setTranslationY(getTop()+Math.max(0,Math.min(getHeight()-m.dp(48),y(index)-m.dp(24))));
  invalidate();bubble.invalidate();
 }
 @Override protected void onSizeChanged(int w,int h,int oldW,int oldH){position();}
 @Override protected void onDetachedFromWindow(){bubble.resetPreview();m.handler.removeCallbacks(hide);super.onDetachedFromWindow();}
 float height(){return Math.max(1,getHeight()-m.dp(48));}
 float y(int i){return m.dp(24)+height()*i/Math.max(1,offsets.size()-1);}
 protected void onDraw(Canvas c){
  if(offsets.size()<2)return;
  float x=getWidth()-m.dp(13),cy=y(index);
  p.setStrokeCap(Paint.Cap.ROUND);p.setColor((m.frost?0x5528272b:m.aurora?0x55191d3c:0x5513262b));p.setStrokeWidth(m.dp(3));c.drawLine(x,y(0),x,y(offsets.size()-1),p);
  p.setColor(0xbfffffff);p.setStrokeWidth(Math.max(1,m.dp(1)));c.drawLine(x,y(0),x,y(offsets.size()-1),p);
  p.setColor(0x70232b34);c.drawCircle(x,cy,m.dp(sliding?10:8),p);
  p.setColor(m.green);c.drawCircle(x,cy,m.dp(sliding?8:6),p);
 }
 public boolean onTouchEvent(MotionEvent e){
  if(offsets.size()<2)return false;
  int type=e.getActionMasked();
  if(type==MotionEvent.ACTION_DOWN){
   if(!revealed||GridScale.compact(m.cols)&&e.getX()<getWidth()-m.dp(21))return false;
   sliding=true;m.handler.removeCallbacks(hide);getParent().requestDisallowInterceptTouchEvent(true);
  }
  if(!sliding)return false;
  if(type==MotionEvent.ACTION_DOWN||type==MotionEvent.ACTION_MOVE||type==MotionEvent.ACTION_UP){
   int next=Math.max(0,Math.min(offsets.size()-1,Math.round((e.getY()-m.dp(24))*(offsets.size()-1)/height())));
   if(type==MotionEvent.ACTION_MOVE&&index==next)return true;
   index=next;int pos=offsets.get(index);int row=m.adapter.rowAt(pos);
   // In the immersive grid the month already sits in the overlay header.
   m.grid.setSelectionFromTop(row,m.adapter.rows.get(row).heading?0:m.dp(48));
   if(type==MotionEvent.ACTION_UP)((Main.PinchGrid)m.grid).hint(pos);
   position();
  }
  if(type==MotionEvent.ACTION_UP||type==MotionEvent.ACTION_CANCEL){
   sliding=false;getParent().requestDisallowInterceptTouchEvent(false);scroll(false);invalidate();
  }
  return true;
 }
}
