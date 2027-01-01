package org.shiguang.album;

import android.animation.*;
import android.app.AlertDialog;
import android.graphics.*;
import android.view.*;
import android.widget.*;
import java.util.*;
import java.util.List;

/** Short-lived transitions keep item identity across ListView recycling. */
final class AlbumMotion {
 final Main m;
 AlbumMotion(Main owner){m=owner;}
 int dp(int n){return m.dp(n);}
 FrameLayout menu,stack;
 Rect source;
 int prior=-1,priorTop,priorNext;
 long lastScroll;
 float travel;
 boolean compact,armed;
 float downX,downY;
 int gesture;
 TextView undo;
 final ArrayList<ImageView> ghosts=new ArrayList<>();
 final ArrayList<Rect> starts=new ArrayList<>();
 static Rect frame(View v, View root){
  int[] p=new int[2],b=new int[2];v.getLocationOnScreen(p);root.getLocationOnScreen(b);
  return new Rect(p[0]-b[0],p[1]-b[1],p[0]-b[0]+v.getWidth(),p[1]-b[1]+v.getHeight());
 }
 private final ViewOutlineProvider tileOutline=new ViewOutlineProvider(){
  @Override public void getOutline(View v,Outline o){
   o.setRoundRect(0,0,v.getWidth(),v.getHeight(),dp(13));
  }
 };
 // During a flight the rounded clip is the only mask. No second opaque
 // background (or alpha layer) is needed behind a fully opaque photograph.
 final class Flight extends Main.Thumbnail{
  Flight(){super(m);setOutlineProvider(tileOutline);setClipToOutline(true);}
  boolean opaqueImage(){
   return getDrawable()!=null&&getDrawable().getOpacity()==PixelFormat.OPAQUE;
  }
  @Override protected void drawPhoto(Canvas c){
   if(!opaqueImage())c.drawColor(m.placeholder);
   super.drawPhoto(c);
  }
  @Override public boolean hasOverlappingRendering(){
   return !opaqueImage()||getForeground()!=null;
  }
 }
 ImageView image(Vault.Item x){return image(x,false);}
 private ImageView image(Vault.Item x,boolean flying){
  Main.Thumbnail a=flying?new Flight():new Main.Thumbnail(m);
  a.setScaleType(ImageView.ScaleType.CENTER_CROP);
  if(!flying){a.setBackground(m.fill(m.placeholder,13));a.setClipToOutline(true);}
  m.guard(a,x);
  Bitmap ready=m.cache.get(x.key());
  if(ready!=null)a.setImageBitmap(ready);
  else{
   a.setImageBitmap(m.fallback(x.key()));
   m.requestPreview(x,false,()->a.isAttachedToWindow(),a::replaceFixed);
  }
  return a;
 }
 static void put(FrameLayout layer,View v,Rect r){
  FrameLayout.LayoutParams p=new FrameLayout.LayoutParams(r.width(),r.height());
  p.leftMargin=r.left;p.topMargin=r.top;layer.addView(v,p);
 }
 static void tween(View view,Rect start,Rect end,float f){
  view.setPivotX(0);view.setPivotY(0);
  view.setTranslationX((end.left-start.left)*f);view.setTranslationY((end.top-start.top)*f);
  view.setScaleX(1+(end.width()/(float)Math.max(1,start.width())-1)*f);
  view.setScaleY(1+(end.height()/(float)Math.max(1,start.height())-1)*f);
 }
 // Use one transform for the whole set. The children keep the original
 // thumbnail, clipping and live document protection throughout the flight.
 ValueAnimator unfolding;
 int generation;
 void stopUnfold(){
  generation++;
  if(unfolding!=null)unfolding.cancel();
 }
 void origin(View v){
  stopUnfold();source=frame(v,m.deck);
 }
 void unfold(boolean reverse){
  stopUnfold();
  if(source==null||!Motion.enabled()){if(reverse)source=null;return;}
  int ticket=generation;
  View grid=m.grid;
  Rect cover=new Rect(source);
  HomeDeck deck=m.deck;
  Runnable go=()->{
   if(ticket!=generation||!deck.isAttachedToWindow()||deck!=m.deck||!reverse&&deck.detail!=1)return;
   FrameLayout layer=new FrameLayout(m);
   Rect bounds=frame(grid,deck);
   float k=Math.min(cover.width()/(float)Math.max(1,bounds.width()),cover.height()/(float)Math.max(1,bounds.height()));
   int[] offset=new int[2],position=new int[2];
   deck.getLocationOnScreen(offset);
   for(int i=0;i<m.grid.getChildCount();i++){
    View row=m.grid.getChildAt(i);
    if(!(row instanceof ViewGroup))continue;
    ViewGroup group=(ViewGroup)row;
    for(int j=0;j<group.getChildCount();j++){
     View tile=group.getChildAt(j);
     if(!(tile.getTag() instanceof Vault.Item)||!tile.isShown())continue;
     Vault.Item x=(Vault.Item)tile.getTag();
     tile.getLocationOnScreen(position);
     int left=position[0]-offset[0],top=position[1]-offset[1];
     Rect large=new Rect(left,top,left+tile.getWidth(),top+tile.getHeight());
     if(Rect.intersects(large,bounds)&&!m.shielded(x))put(layer,image(x,true),large);
    }
   }
   if(layer.getChildCount()==0)return;
   // On the return path animate child properties on a stationary parent.
   // This bounds GPU damage to the moving images rather than the full deck.
   Rect[] targets=reverse?new Rect[layer.getChildCount()]:null;
   Rect[] origins=reverse?new Rect[layer.getChildCount()]:null;
   if(reverse)for(int i=0;i<layer.getChildCount();i++){
    View v=layer.getChildAt(i);
    FrameLayout.LayoutParams lp=(FrameLayout.LayoutParams)v.getLayoutParams();
    Rect r=new Rect(lp.leftMargin,lp.topMargin,lp.leftMargin+lp.width,lp.topMargin+lp.height);
    Rect clip=new Rect(r);clip.intersect(bounds);clip.offset(-r.left,-r.top);
    v.setClipBounds(clip);
    int left=cover.centerX()+Math.round((r.left-bounds.centerX())*k);
    int top=cover.centerY()+Math.round((r.top-bounds.centerY())*k);
    origins[i]=r;targets[i]=new Rect(left,top,left+Math.max(1,Math.round(lp.width*k)),top+Math.max(1,Math.round(lp.height*k)));
   }else layer.setClipBounds(bounds);
   layer.setPivotX(bounds.exactCenterX());layer.setPivotY(bounds.exactCenterY());
   layer.setTag(this);deck.addView(layer,new FrameLayout.LayoutParams(-1,-1));
   GridView albums=reverse&&deck.pages[1]!=null?deck.pages[1].findViewWithTag("directory"):null;
   if(!reverse){grid.animate().cancel();grid.setAlpha(0);}
   ValueAnimator clock=ValueAnimator.ofFloat(0,1);
   unfolding=clock;clock.setDuration(480);
   clock.addUpdateListener(b->{
    float t=b.getAnimatedFraction(),f=reverse?t:1-t,scale=1+(k-1)*f;
    if(reverse){
     for(int i=0;i<layer.getChildCount();i++)tween(layer.getChildAt(i),origins[i],targets[i],f);
    }else{
    layer.setTranslationX((cover.exactCenterX()-bounds.exactCenterX())*f);
    layer.setTranslationY((cover.exactCenterY()-bounds.exactCenterY())*f);
    layer.setScaleX(scale);layer.setScaleY(scale);
    }
    if(t>5f/6)for(int i=0;i<layer.getChildCount();i++)layer.getChildAt(i).setAlpha((1-t)*6);
    // Reveal directory labels as the grid clears their bounds.
    if(albums!=null)captions(albums,cover,bounds,f,scale,Math.max(0,1-(1-t)*15));
    if(!reverse){
     float p=Math.max(0,Math.min(1,(b.getCurrentPlayTime()-315)/155f));
     grid.setAlpha(b.getInterpolator().getInterpolation(p));
    }
   });
   clock.addListener(new AnimatorListenerAdapter(){
    @Override public void onAnimationEnd(Animator animation){
     if(albums!=null)captions(albums,cover,bounds,1,k,1);
     if(unfolding==clock){unfolding=null;grid.setAlpha(1);}
     if(layer.getParent()==deck)deck.removeView(layer);
    }
   });
   clock.start();
  };
  if(reverse){grid.animate().cancel();grid.setAlpha(1);go.run();source=null;}
  else grid.getViewTreeObserver().addOnPreDrawListener(new ViewTreeObserver.OnPreDrawListener(){
   public boolean onPreDraw(){grid.getViewTreeObserver().removeOnPreDrawListener(this);go.run();return true;}
  });
 }
 private void captions(GridView list,Rect cover,Rect bounds,float progress,float scale,float minimum){
  float cx=bounds.exactCenterX()+(cover.exactCenterX()-bounds.exactCenterX())*progress;
  float cy=bounds.exactCenterY()+(cover.exactCenterY()-bounds.exactCenterY())*progress;
  float halfW=bounds.width()*.5f*scale;
  float halfH=bounds.height()*.5f*scale;
  for(int i=0;i<list.getChildCount();i++){
   if(!(list.getChildAt(i) instanceof ViewGroup))continue;
   ViewGroup card=(ViewGroup)list.getChildAt(i);
   if(card.getChildCount()<2)continue;
   float left=list.getX()+card.getX(),top=list.getY()+card.getY();
   float gap=Math.max(Math.max(left-cx,cx-left-card.getWidth())-halfW,
       Math.max(top+card.getChildAt(1).getTop()-cy,cy-top-card.getHeight())-halfH);
   float alpha=Math.min(1,Math.max(minimum,gap/dp(12)));
   for(int j=1;j<card.getChildCount();j++)card.getChildAt(j).setAlpha(alpha);
  }
 }
 void scroll(int first){
  if(m.grid==null||m.filters==null||m.grid.getChildCount()==0)return;
  int y=m.grid.getChildAt(0).getTop();
  // Compare the same row across recycling, even when the first row changes.
  int next=m.grid.getChildCount()>1?m.grid.getChildAt(1).getTop():m.grid.getChildAt(0).getBottom();
  int delta=first==prior?priorTop-y:first==prior+1?priorNext-y:first==prior-1?priorTop-next:0;
  priorTop=y;priorNext=next;prior=first;
  if(m.guide!=null||m.selection.active||!m.filters.isShown()||m.deck==null||!m.deck.mainGrid()
     ||!Motion.enabled()||first==0&&y>=m.grid.getPaddingTop()-dp(4)){
   travel=0;lastScroll=0;expandDock();return;
  }
  if(delta==0)return;
  long now=android.os.SystemClock.uptimeMillis(),dt=now-lastScroll;lastScroll=now;
  // Decaying distance in dp over roughly 100 ms. One jump cannot trigger it.
  travel=(dt>170?0:travel*(float)Math.exp(-dt/100f))+Math.min(62f,Math.abs(delta)/m.getResources().getDisplayMetrics().density);
  if(travel>=(compact?42f:78f)){
   m.filters.removeCallbacks(wake);
   m.filters.postDelayed(wake,420);
   if(compact)return;
   compact=true;
   for(int i=0;i<m.filters.getChildCount();i++)m.filters.getChildAt(i).animate().alpha(0).setDuration(130).start();
   m.filters.animate().translationY(m.filters.getHeight()*.32f).scaleX(.32f).scaleY(.28f).setDuration(210).setInterpolator(Motion.OUT).start();
  }
 }
 final Runnable wake=this::expandDock;
 void expandDock(){
  if(m.filters==null||!compact)return;
  compact=false;travel=0;lastScroll=0;
  m.filters.removeCallbacks(wake);
  for(int i=0;i<m.filters.getChildCount();i++)m.filters.getChildAt(i).animate().alpha(1).setDuration(Motion.enabled()?190:0).start();
  m.filters.animate().translationY(0).scaleX(1).scaleY(1).setDuration(Motion.enabled()?210:0).setInterpolator(Motion.OUT).start();
  m.filters.invalidate();
 }
 void restoreStage(){
  if(m.infoShade!=null)m.infoShade.follow=null;
  if(m.stage!=null){m.stage.setScaleX(1);m.stage.setScaleY(1);m.stage.setTranslationY(0);}
 }
 boolean touch(Main.PinchGrid grid,MotionEvent e){
  int act=e.getActionMasked();
  if(act==MotionEvent.ACTION_DOWN){
   int serial=++gesture;armed=false;
   downX=e.getX();downY=e.getY();
   int index=grid.hit(downX,downY);
   if(index<0||index>=m.shown.size()||m.busy||m.guide!=null)return false;
   Vault.Item x=m.shown.get(index);View v=grid.findViewWithTag(x);
   if(v==null||m.shielded(x))return false;
   Rect r=frame(v,grid);
   boolean group=m.selection.active&&m.selection.has(x.tag);
   boolean peek=!m.selection.active&&r.width()>=dp(68)&&downX>=r.centerX()&&downY<r.centerY();
   if(group||peek){
    armed=true;
    grid.postDelayed(()->{
     if(serial!=gesture||!armed||index>=m.shown.size()||m.shown.get(index)!=x||!grid.isShown()||m.selection.active!=group)return;
     if(grid.findViewWithTag(x)!=v||grid.hit(downX,downY)!=index||m.shielded(x))return;
     armed=false;grid.cancelLongPress();v.cancelLongPress();grid.getParent().requestDisallowInterceptTouchEvent(true);
     lift(x,group,grid);
    },270);
   }
  }
  if(act==MotionEvent.ACTION_CANCEL||act==MotionEvent.ACTION_UP||e.getPointerCount()!=1||
     Math.abs(e.getX()-downX)>dp(8)||Math.abs(e.getY()-downY)>dp(8))armed=false;
  if(stack==null)return false;
  if(act==MotionEvent.ACTION_MOVE&&e.getPointerCount()==1&&m.selection.active){
   stack.setTranslationX(e.getX()-downX);stack.setTranslationY(e.getY()-downY);
  }
  if(act==MotionEvent.ACTION_UP||act==MotionEvent.ACTION_CANCEL||e.getPointerCount()!=1){
   grid.cancelChild(e);drop();
  }
  return true;
 }
 void lift(Vault.Item x,boolean batch,View grid){
  FrameLayout layer=stack=new FrameLayout(m);
  m.deck.addView(layer,new FrameLayout.LayoutParams(-1,-1));
  if(!batch){
   layer.setBackgroundColor(0x58000000);layer.setAlpha(0);
   layer.animate().alpha(1).setDuration(Motion.enabled()?180:0).start();
  }
  int limit=m.deck.getHeight();
  if(!batch&&m.filters.isShown()&&m.filters.getHeight()>0){
   int top=frame(m.filters,m.deck).top;
   if(top>dp(60))limit=Math.min(limit,top);
  }
  int side=batch?dp(104):Math.max(1,Math.min(Math.min(m.deck.getWidth()-dp(30),limit-dp(28)),dp(305)));
  Rect from=frame(grid,m.deck);
  int cx=Math.max(side/2+dp(8),Math.min(m.deck.getWidth()-side/2-dp(batch?28:8),from.left+(int)downX));
  int cy=Math.max(side/2+dp(12),Math.min(limit-side/2-dp(12),from.top+(int)downY-dp(48)));
  List<Vault.Item> list=new ArrayList<>();list.add(x);
  if(batch)for(Vault.Item it:m.shown){
   if(list.size()==4)break;
   if(x!=it&&m.selection.has(it.tag)&&!m.shielded(it)&&m.grid.findViewWithTag(it)!=null)list.add(it);
  }
  for(int i=list.size()-1;i>=0;i--){
   Vault.Item it=list.get(i);ImageView v=image(it);
   Rect start=frame(m.grid.findViewWithTag(it),m.deck);
   starts.add(start);ghosts.add(v);
   int left=cx-side/2+i*dp(7),top=cy-side/2+i*dp(5);
   Rect dest=new Rect(left,top,left+side,top+side);
   put(layer,v,dest);v.setPivotX(0);v.setPivotY(0);tween(v,dest,start,1);
   v.animate().translationX(0).translationY(0).rotation(batch?new float[]{-3,5,-7,9}[i]:0).scaleX(1).scaleY(1).setDuration(Motion.enabled()?batch?350:270:0).setInterpolator(Motion.OUT).start();
  }
  if(batch){
   TextView count=m.text(String.valueOf(m.selection.count()),15,m.accentInk,true);count.setGravity(Gravity.CENTER);
   count.setBackground(m.fill(m.green,22));
   put(layer,count,new Rect(cx+side/2-dp(33),cy-side/2-dp(8),cx+side/2+dp(5),cy-side/2+dp(30)));
  }
 }
 void drop(){
  if(stack==null)return;
  FrameLayout layer=stack;stack=null;
  layer.animate().translationX(0).translationY(0).alpha(.05f).setDuration(Motion.enabled()?270:0).withEndAction(()->{
   if(layer.getParent() instanceof ViewGroup)((ViewGroup)layer.getParent()).removeView(layer);
  }).start();
  for(int i=0;i<ghosts.size();i++){
   View v=ghosts.get(i);Rect r=starts.get(i);
   v.animate().cancel();
   v.animate().rotation(0).translationX(r.left-v.getLeft()).translationY(r.top-v.getTop()).scaleX(r.width()/(float)Math.max(1,v.getWidth())).scaleY(r.height()/(float)Math.max(1,v.getHeight())).setDuration(260).start();
  }
  ghosts.clear();starts.clear();
 }
 void dismiss(Runnable done){
  FrameLayout layer=menu;if(layer==null)return;menu=null;
  View panel=layer.getChildAt(0);
  panel.animate().cancel();
  panel.animate().translationY(panel.getHeight()).alpha(0).setDuration(Motion.enabled()?320:0).withEndAction(()->{
   if(layer.getParent() instanceof ViewGroup)((ViewGroup)layer.getParent()).removeView(layer);
   if(done!=null&&m.viewerBody!=null&&m.sequence!=null)done.run();
  }).start();
 }
 void menu(){
  if(menu!=null||m.sequence==null||m.infoShade!=null||m.viewerBody==null||m.player!=null)return;
  FrameLayout layer=menu=new FrameLayout(m);
  layer.setOnClickListener(v->dismiss(null));
  LinearLayout panel=m.row(true);panel.setBackground(Ui.panel(m,24));panel.setClickable(true);m.pad(panel,10,9);
  FrameLayout.LayoutParams p=new FrameLayout.LayoutParams(Math.min(m.viewerBody.getWidth()-dp(24),dp(388)),-2,Gravity.BOTTOM|Gravity.CENTER_HORIZONTAL);
  p.bottomMargin=dp(14);layer.addView(panel,p);
  option(panel,"照片详情",m::showInfo);
  Vault.Item x=m.sequence.get(m.at);
  if(!x.video&&!m.shielded(x))option(panel,"查找相似照片",()->{m.findSimilar(x);});
  List<Integer> burst=nearby();
  if(burst.size()>1)option(panel,"展开连拍",()->fan(burst));
  if(m.tab==4&&m.resultTitle.startsWith("相册 · "))option(panel,"从本机相册移出",()->remove(x));
  m.viewerBody.addView(layer,new FrameLayout.LayoutParams(-1,-1));
  enter(panel);
 }
 void option(LinearLayout panel,String label,Runnable task){
  TextView b=m.button(label,false,()->dismiss(task));b.setBackgroundColor(Color.TRANSPARENT);
  b.setGravity(Gravity.CENTER_VERTICAL|Gravity.START);m.pad(b,18,8);m.add(panel,b,-1,dp(48),0,0);
 }
 void enter(LinearLayout panel){
  if(!Motion.enabled())return;
  panel.setTranslationY(dp(110));panel.setAlpha(0);
  panel.animate().translationY(0).alpha(1).setDuration(320).setInterpolator(Motion.OUT).start();
  for(int i=0;i<panel.getChildCount();i++){
   View v=panel.getChildAt(i);v.setAlpha(0);
   v.animate().alpha(1).setStartDelay(i*35).setDuration(185).start();
  }
 }
 List<Integer> nearby(){
  List<Integer> ids=new ArrayList<>();Vault.Item x=m.sequence.get(m.at);
  if(x.video||m.shielded(x))return ids;
  try{
   long t=stamp(x);
   for(int j=Math.max(0,m.at-6);j<Math.min(m.sequence.size(),m.at+7);j++){
    Vault.Item y=m.sequence.get(j);
    if(y.video||m.shielded(y)||!x.album.equals(y.album))continue;
    if(Math.abs(stamp(y)-t)<=2)ids.add(j);
   }
   while(ids.size()>6)ids.remove(m.at-ids.get(0)>ids.get(ids.size()-1)-m.at?0:ids.size()-1);
  }catch(RuntimeException ignored){ids.clear();}
  return ids;
 }
 long stamp(Vault.Item x){return java.time.LocalDateTime.parse(x.date.substring(0,19).replace(' ','T')).toEpochSecond(java.time.ZoneOffset.UTC);}
 void fan(List<Integer> ids){
  if(menu!=null||m.viewerBody==null)return;
  FrameLayout layer=menu=new FrameLayout(m),panel=new FrameLayout(m);
  layer.setOnClickListener(v->dismiss(null));int w=m.viewerBody.getWidth(),side=Math.min(dp(100),(w-dp(10))/ids.size());
  FrameLayout.LayoutParams fanParams=new FrameLayout.LayoutParams(-1,side+dp(85),Gravity.BOTTOM);
  int desired=m.viewerBottom==null?dp(55):m.viewerBottom.getHeight();
  fanParams.bottomMargin=Math.max(0,Math.min(desired,m.viewerBody.getHeight()-fanParams.height));
  layer.addView(panel,fanParams);
  for(int i=0;i<ids.size();i++){
   int j=ids.get(i);float f=i-(ids.size()-1)*.5f;
   ImageView v=image(m.sequence.get(j));int left=(w-side)/2+(int)(f*(side-2));
   put(panel,v,new Rect(left,dp(22),left+side,dp(22)+side));
   v.setTranslationX((w-side)/2-left);v.setOnClickListener(b->dismiss(()->m.display(j)));
   float scale=Math.max(.82f,1.14f-Math.abs(f)*.12f);
   v.setScaleX(.84f);v.setScaleY(.84f);
   v.animate().translationX(0).scaleX(scale).scaleY(scale).rotation(f*4).translationY(dp(6)*f*f).setDuration(Motion.enabled()?460:0).setInterpolator(Motion.OUT).start();
  }
  m.viewerBody.addView(layer,new FrameLayout.LayoutParams(-1,-1));
 }
 String hidden(String title){return "bookHidden:"+title;}
 void remove(Vault.Item x){
  final String title=m.resultTitle;
  if(!title.startsWith("相册 · ")||m.tab!=4||m.viewer==null)return;
  Set<String> changed=new HashSet<>(m.vault.pref.getStringSet(hidden(title),Collections.emptySet()));
  if(!changed.add(x.id))return;
  m.vault.pref.edit().putStringSet(hidden(title),changed).apply();
  m.viewer.dismiss();
  refresh(title,x.id,false);
  FrameLayout parent=m.deck;
  if(undo!=null&&undo.getParent()==parent)parent.removeView(undo);
  TextView b=undo=m.button("已从本机相册移出    撤回",false,()->{});
  b.setBackground(Ui.panel(m,22));m.pad(b,22,14);b.setElevation(dp(6));
  FrameLayout.LayoutParams lp=new FrameLayout.LayoutParams(-2,-2,Gravity.BOTTOM|Gravity.CENTER_HORIZONTAL);lp.bottomMargin=dp(42);
  parent.addView(b,lp);Motion.rise(b,dp(30),210);
  b.setOnClickListener(v->{
   if(undo!=b)return;
   parent.removeView(b);undo=null;
   Set<String> now=new HashSet<>(m.vault.pref.getStringSet(hidden(title),Collections.emptySet()));
   if(!now.remove(x.id))return;
   m.vault.pref.edit().putStringSet(hidden(title),now).apply();
   refresh(title,x.id,true);
  });
  b.postDelayed(()->{if(undo==b){parent.removeView(b);undo=null;}},6500);
 }
 void refresh(String title,String key,boolean restoring){
  m.deck.invalidatePage(1);
  if(!title.equals(m.resultTitle)||m.tab!=4||m.deck.detail!=1)return;
  Map<String,Rect> old=new HashMap<>();
  for(int i=0;i<m.grid.getChildCount();i++){
   View line=m.grid.getChildAt(i);if(!(line instanceof ViewGroup))continue;
   ViewGroup row=(ViewGroup)line;
   for(int j=0;j<row.getChildCount();j++){
    View v=row.getChildAt(j);
    if(v.getTag() instanceof Vault.Item)old.put(((Vault.Item)v.getTag()).id,frame(v,m.grid));
   }
  }

  int first=m.grid.getFirstVisiblePosition(),y=m.grid.getChildCount()==0?0:m.grid.getChildAt(0).getTop()-m.grid.getPaddingTop();
  List<String> items=new ArrayList<>(new Books(m).all().getOrDefault(title.substring("相册 · ".length()),Collections.emptySet()));
  items.removeAll(m.vault.pref.getStringSet(hidden(title),Collections.emptySet()));
  m.setResults(4,title,items);
  m.grid.setSelectionFromTop(first,y);
  m.grid.getViewTreeObserver().addOnPreDrawListener(new ViewTreeObserver.OnPreDrawListener(){
   public boolean onPreDraw(){
    m.grid.getViewTreeObserver().removeOnPreDrawListener(this);
    if(!Motion.enabled()||!title.equals(m.resultTitle))return true;
    for(int i=0;i<m.grid.getChildCount();i++){
     View line=m.grid.getChildAt(i);if(!(line instanceof ViewGroup))continue;
     ViewGroup row=(ViewGroup)line;
     for(int j=0;j<row.getChildCount();j++){
      View v=row.getChildAt(j);
      if(!(v.getTag() instanceof Vault.Item))continue;
      String id=((Vault.Item)v.getTag()).id;Rect r=old.get(id),dest=frame(v,m.grid);
      if(r!=null){v.setTranslationX(r.left-dest.left);v.setTranslationY(r.top-dest.top);}
      else if(id.equals(key)&&restoring){v.setAlpha(0);v.setTranslationY(dp(48));}
      else continue;
      v.animate().translationX(0).translationY(0).alpha(1).setDuration(420).setInterpolator(Motion.OUT).start();
     }
    }
    return true;
   }
  });
 }
 void covers(String path,List<Vault.Item> rows,Vault.Item current){
  if(rows==null||rows.isEmpty()||current==null)return;
  LinearLayout body=m.row(true);m.pad(body,12,6);
  FrameLayout area=new FrameLayout(m);
  ImageView hero=image(current);area.addView(hero,new FrameLayout.LayoutParams(-1,-1));
  m.add(body,area,-1,dp(152),0,4);
  GridView options=new GridView(m);options.setNumColumns(3);options.setHorizontalSpacing(dp(6));options.setVerticalSpacing(dp(6));
  options.setAdapter(new BaseAdapter(){
   public int getCount(){return rows.size();}
   public Vault.Item getItem(int i){return rows.get(i);}
   public long getItemId(int i){return i;}
   public View getView(int i,View old,ViewGroup parent){
    ImageView v=image(getItem(i));v.setLayoutParams(new AbsListView.LayoutParams(-1,Math.max(dp(65),options.getColumnWidth())));return v;
   }
  });
  m.add(body,options,-1,dp(215),0,5);
  String title=path.startsWith("\0")?path.substring(1):path;
  if(path.startsWith("\0")&&m.vault.pref.contains(hidden(title))){
   m.add(body,m.button("恢复本机移出项",false,()->{
    m.vault.pref.edit().remove(hidden(title)).apply();m.deck.invalidatePage(1);m.toast("已恢复");
   }),-1,dp(46),0,0);
  }
  AlertDialog d=new Prompt(m).setTitle("更换封面").setView(body).setNegativeButton("完成",null)
   .setNeutralButton("自动",(a,i)->{m.vault.pref.edit().remove("cover:"+path).apply();m.deck.invalidatePage(1);}).create();
  final Vault.Item[] before={current};
  options.setOnItemClickListener((a,v,i,k)->{
   Vault.Item next=rows.get(i);
   if(before[0]==next)return;
   m.vault.pref.edit().putString("cover:"+path,next.id).apply();m.deck.invalidatePage(1);
   FrameLayout layer=new FrameLayout(m);

   ViewGroup content=(ViewGroup)d.findViewById(android.R.id.content);
   Rect start=frame(v,content),dest=frame(area,content);
   ImageView old=image(before[0]),fresh=image(next);put(layer,old,dest);put(layer,fresh,start);
   content.addView(layer,new ViewGroup.LayoutParams(-1,-1));layer.setClickable(true);
   area.removeAllViews();area.addView(image(next),new FrameLayout.LayoutParams(-1,-1));before[0]=next;
   ValueAnimator anim=ValueAnimator.ofFloat(0,1);anim.setDuration(Motion.enabled()?460:0);
   anim.addUpdateListener(b->{float t=b.getAnimatedFraction();tween(old,dest,start,t);tween(fresh,start,dest,t);old.setAlpha(1-t);});
   anim.addListener(new AnimatorListenerAdapter(){public void onAnimationEnd(Animator a){content.removeView(layer);}});anim.start();
  });
  d.show();
 }
}
