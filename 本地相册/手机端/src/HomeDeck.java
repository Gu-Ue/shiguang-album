package org.shiguang.album;

import android.animation.ValueAnimator;
import android.view.*;
import android.widget.*;

/** Six destinations. Photos and Keep share a single expensive timeline. */
final class HomeDeck extends FrameLayout {
 final Main m;
 final LinearLayout timeline;
 final View[] pages=new View[HomeSwipe.ORDER.length];
 AlbumAssistant assistant;
 Main.AlbumDirectory albums;
 final int[] rows=new int[pages.length], tops=new int[pages.length];
 final boolean[] stale=new boolean[pages.length];
 Main.GridAnchor timelineAnchor;
 int slot,detail=-1;
 private int next=-1;
 private float x,y,fraction;
 private long down;
 private boolean candidate,drag;
 private final int slop;
 private ValueAnimator settle;
 HomeDeck(Main owner){
  super(owner);m=owner;slop=ViewConfiguration.get(owner).getScaledTouchSlop();
  timeline=m.row(true);pages[0]=pages[3]=timeline;addView(timeline);
  setMotionEventSplittingEnabled(false);
 }
 Motion.Dock dock(){return (Motion.Dock)m.filters;}
 boolean mainGrid(){return slot==0||slot==3||detail>=0;}
 int current(){return detail>=0?detail:slot;}
 void remember(){
  if(detail>=0)return;
  View v=pages[slot];
  if(v==null)return;
  if(v==timeline){
   if(m.tab!=(slot==3?6:0)||!m.q.isEmpty()||v.getVisibility()!=VISIBLE)return;
   if(slot==0)timelineAnchor=m.gridAnchor();
   v=m.grid;
  }
  if(v instanceof ScrollView)tops[slot]=v.getScrollY();
  else{
   AbsListView list=v instanceof AbsListView?(AbsListView)v:v.findViewWithTag("directory");
   if(list!=null&&list.getChildCount()>0){
    rows[slot]=list.getFirstVisiblePosition();tops[slot]=list.getChildAt(0).getTop()-list.getPaddingTop();
   }
  }
 }
 void invalidatePage(int i){
  stale[i]=true;
  if(slot==i&&detail<0&&next<0&&settle==null)m.handler.post(()->{
   if(m.isDestroyed()||m.isFinishing())return;
   if(slot==i&&detail<0&&stale[i]&&next<0&&settle==null){remember();prepare(i);}
  });
 }
 void prepare(int i){
  if(i==0||i==3){
   int tab=i==3?6:0;
   if(m.tab!=tab||!m.q.isEmpty()||m.find.getVisibility()==VISIBLE)m.go(tab);
   m.grid.setSelectionFromTop(rows[i],tops[i]);
   if(i==0)m.restoreAnchor(timelineAnchor,false);
   return;
  }
  View old=pages[i];
  if(old!=null&&!stale[i])return;
  if(i==1&&albums!=null&&old==albums.body&&albums.reusable()){
   stale[i]=false;
   albums.reload();
   albums.notifyDataSetChanged();
   albums.list.setSelectionFromTop(rows[i],tops[i]);
   return;
  }
  String term="";
  if(old!=null){
   EditText input=old.findViewWithTag("query");
   if(input!=null)term=input.getText().toString();
   removeView(old);
  }
  stale[i]=false;
  if(i==HomeSwipe.AI&&assistant==null)assistant=new AlbumAssistant(m,"resume",new java.util.ArrayList<>());
  if(i==1)albums=m.new AlbumDirectory();
  View v=i==HomeSwipe.AI?assistant.body:i==1?albums.body:i==2?m.peopleHome():m.managementHome();
  pages[i]=v;addView(v);
  EditText input=v.findViewWithTag("query");
  if(input!=null&&!term.isEmpty()){
   ((View)input.getParent()).setVisibility(VISIBLE);input.setText(term);
   View toggle=v.findViewWithTag("toggleSearch");
   toggle.setContentDescription("收起搜索");toggle.setBackground(m.touchSurface(m.pale,22));
  }
  GridView grid=v.findViewWithTag("directory");
  if(grid!=null&&(rows[i]!=0||tops[i]!=0)){
   int first=rows[i],offset=tops[i];
   grid.post(()->{if(pages[i]==v)grid.setSelectionFromTop(first,offset);});
  }

 }
 void showOnly(View v){
  for(int j=0;j<getChildCount();j++){
   View child=getChildAt(j);
   if(child.getTag()==m.movement)continue;
   child.setTranslationX(0);child.setVisibility(child==v?VISIBLE:GONE);
  }
 }
 // No outgoing page exists during activity recreation.
 void restore(int i,int parent){
  if(!m.visiblePage(i)&&i!=4||parent>=0&&!m.visiblePage(parent)){
   open(HomeSwipe.first(m.homePages));return;
  }
  slot=i;detail=parent;
  if(parent>=0){
   m.backHome.setVisibility(VISIBLE);m.filters.setVisibility(GONE);
  }else if(!mainGrid()){
   prepare(i);showOnly(pages[i]);
  }
  refresh();
 }
 void openDetail(int parent){
  remember();clearFocus();detail=parent;showOnly(timeline);
  m.backHome.setVisibility(VISIBLE);m.filters.setVisibility(GONE);
  m.renderedSlot=-1;
 }
 void open(int i){
  if(i==1&&detail==1)m.movement.unfold(true);else m.movement.stopUnfold();
  m.movement.expandDock();
  if(i<0||i>=pages.length||(!m.visiblePage(i)&&i!=4))return;
  if(settle!=null)settle.end();
  if(next>=0)finish(false);
  remember();clearFocus();m.hideSearch();
  detail=-1;m.backHome.setVisibility(GONE);m.filters.setVisibility(VISIBLE);
  prepare(i);slot=i;showOnly(pages[i]);refresh();
 }
 void openAssistant(AlbumAssistant page){
  if(!m.visiblePage(HomeSwipe.AI))return;
  if(assistant!=null&&(assistant.busy||assistant.waiting)){
   m.toast("请先完成或停止当前对话");return;
  }
  m.stopSelection();
  if(pages[HomeSwipe.AI]!=null)removeView(pages[HomeSwipe.AI]);
  pages[HomeSwipe.AI]=null;assistant=page;open(HomeSwipe.AI);
 }
 void refresh(){
  if(slot==HomeSwipe.AI&&detail<0&&assistant!=null)assistant.activate();
  m.renderedSlot=-1;m.nav();m.assistantDock.sync();
  if(stale[slot]&&slot!=0&&slot!=3)invalidatePage(slot);
 }
 boolean reserved(View v,float px,float py){
  if(v instanceof HorizontalScrollView||v instanceof EditText||v instanceof MonthRail)return true;
  if(v instanceof AbsListView)return false;
  if(v instanceof ViewGroup){
   ViewGroup group=(ViewGroup)v;
   for(int j=group.getChildCount()-1;j>=0;j--){
    View child=group.getChildAt(j);
    float cx=px+v.getScrollX()-child.getLeft(),cy=py+v.getScrollY()-child.getTop();
    if(child.getVisibility()==VISIBLE&&cx>=0&&cy>=0&&cx<child.getWidth()&&cy<child.getHeight()
       &&reserved(child,cx,cy))return true;
   }
  }
  return false;
 }
 @Override public boolean onInterceptTouchEvent(MotionEvent e){
  int action=e.getActionMasked();
  if(action==MotionEvent.ACTION_DOWN){
   if(settle!=null)settle.end();
   x=e.getX();y=e.getY();down=e.getEventTime();drag=false;
   int edge=m.dp(26);
   if(android.os.Build.VERSION.SDK_INT>=29&&getRootWindowInsets()!=null){
    android.graphics.Insets in=getRootWindowInsets().getSystemGestureInsets();
    edge=Math.max(edge,Math.max(in.left,in.right));
   }
   candidate=detail<0&&!m.selection.active&&m.guide==null&&x>edge&&x<getWidth()-edge
     &&(!mainGrid()||m.find.getVisibility()!=VISIBLE)&&!reserved(this,x,y);
  }
  if(e.getPointerCount()>1||m.selection.active||action==MotionEvent.ACTION_CANCEL)candidate=false;
  if(candidate&&action==MotionEvent.ACTION_MOVE){
   float dx=e.getX()-x,dy=Math.abs(e.getY()-y);
   // A diagonal start over a settings row belongs to the vertical scroller.
   if(slot==4&&dy>slop*.55f&&Math.abs(dx)<dy*2.2f)candidate=false;
   else if(dy>slop&&dy*1.5f>=Math.abs(dx))candidate=false;
   else if(Math.abs(dx)>slop&&Math.abs(dx)>dy*1.5f){
    int i=HomeSwipe.target(slot,dx,m.homePages);candidate=false;
    if(i<0||i>=pages.length)return false;
    remember();next=i;drag=true;
    // Photos and Keep share one timeline. Switch its filter only on commit.
    if(pages[slot]!=pages[i]){prepare(i);pages[i].setVisibility(VISIBLE);}
    move(dx);return true;
   }
  }
  return drag;
 }
 @Override public boolean onTouchEvent(MotionEvent e){
  if(!drag){
   if(e.getPointerCount()>1)candidate=false;
   if(candidate&&e.getActionMasked()==MotionEvent.ACTION_MOVE)onInterceptTouchEvent(e);
   return true;
  }
  int action=e.getActionMasked();
  if(action==MotionEvent.ACTION_MOVE){move(e.getX()-x);return true;}
  if(action==MotionEvent.ACTION_UP||action==MotionEvent.ACTION_CANCEL||action==MotionEvent.ACTION_POINTER_DOWN){
   if(action==MotionEvent.ACTION_UP)move(e.getX()-x);
   boolean commit=action==MotionEvent.ACTION_UP&&HomeSwipe.commit(fraction,getWidth(),
     getResources().getDisplayMetrics().density,e.getEventTime()-down);
   drag=false;candidate=false;
   if(!Motion.enabled()){finish(commit);return true;}
   settle=ValueAnimator.ofFloat(fraction,commit?1:0);
   settle.setDuration(Motion.BASE);settle.setInterpolator(Motion.OUT);
   settle.addUpdateListener(a->drawPages((float)a.getAnimatedValue()));
   settle.addListener(new android.animation.AnimatorListenerAdapter(){
    @Override public void onAnimationEnd(android.animation.Animator a){settle=null;finish(commit);}
   });
   settle.start();
  }
  return true;
 }
 int direction(){return Integer.signum(HomeSwipe.position(m.homePages,next)-HomeSwipe.position(m.homePages,slot));}
 void move(float dx){
  fraction=Math.max(0,Math.min(1,-dx*direction()/Math.max(1,getWidth())));
  drawPages(Motion.enabled()?fraction:0);
 }
 void drawPages(float f){
  if(next<0)return;
  int direction=direction();
  if(pages[slot]==pages[next])timeline.setTranslationX(-direction*m.dp(18)*f);
  else{
   float span=direction*getWidth();
   pages[slot].setTranslationX(-span*f);pages[next].setTranslationX(span*(1-f));
  }
  dock().follow(HomeSwipe.position(m.homePages,slot)+direction*f);
 }
 void finish(boolean commit){
  if(commit){clearFocus();m.hideSearch();if(pages[slot]==pages[next])prepare(next);slot=next;}
  next=-1;drag=candidate=false;showOnly(pages[slot]);refresh();
 }
 @Override protected void onDetachedFromWindow(){
  if(settle!=null)settle.end();
  if(next>=0)finish(false);
  super.onDetachedFromWindow();
 }
}
