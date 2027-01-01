package org.shiguang.album;

import static org.junit.Assert.*;
import static org.shiguang.album.DocumentSelectionTest.*;
import android.os.SystemClock;
import android.view.*;
import android.widget.*;
import org.junit.Test;
import org.junit.runner.RunWith;
import org.robolectric.RobolectricTestRunner;
import org.robolectric.annotation.*;

@RunWith(RobolectricTestRunner.class)
@Config(sdk=33,manifest=Config.NONE,qualifiers="w412dp-h820dp-mdpi")
@LooperMode(LooperMode.Mode.PAUSED)
public class AssistantDockTest {
 private Main a;
 private int originalMode;
 private AlbumAssistant b;
 private void init(int w,int h)throws Exception{
  a=boot();originalMode=a.getWindow().getAttributes().softInputMode;a.deck.restore(HomeSwipe.AI,-1);idle(80);
  b=a.deck.assistant;b.feed.removeAllViews();b.feed.addView(new View(a),-1,4000);
  layout(a.root,w,h);b.scroller.scrollTo(0,1250);
 }
 private void swipe(int delta,long delay){
  long down=SystemClock.uptimeMillis();
  for(int i=0;i<=5;i++){
   MotionEvent e=MotionEvent.obtain(down,down+i*delay,i==0?0:i==5?1:2,75,125+Math.min(i,4)*delta,0);
   b.scroller.dispatchTouchEvent(e);e.recycle();
  }
 }
 @Test public void rapidEitherDirectionIdleAndManualReveal()throws Exception{
  init(412,820);
  int top=b.compose.getTop();
  for(int d:new int[]{-40,40}){
   swipe(d,21);idle(270);layout(a.root,412,820);
   int y=b.scroller.getScrollY();
   assertEquals(View.VISIBLE,a.assistantDock.getVisibility());
   assertTrue(b.compose.getTop()>top+30);
   idle(800);assertEquals(0f,a.filters.getAlpha(),.01f);
   if(d>0)a.assistantDock.performClick();else idle(300);
   idle(240);layout(a.root,412,820);
   assertEquals(y,b.scroller.getScrollY());assertEquals(top,b.compose.getTop());
   assertEquals(1f,a.filters.getAlpha(),0);
  }
 }
 @Test public void slowDragAndAutomaticScrollStayOpen()throws Exception{
  init(800,360);swipe(10,120);b.scroller.scrollTo(0,2444);b.scroller.fullScroll(View.FOCUS_DOWN);
  idle(320);assertEquals(View.INVISIBLE,a.assistantDock.getVisibility());assertEquals(1f,a.filters.getAlpha(),0);
 }
 @Test public void keyboardMotionReversesAndPreservesDraft()throws Exception{
  init(412,820);b.input.setText("保留草稿");b.input.setSelection(2);
  for(int[] size:new int[][]{{412,820,355},{800,360,242},{412,820,355}}){
   int w=size[0],h=size[1];layout(a.root,w,h);
   int origin=b.compose.getBottom(),last=origin;
   for(int step:new int[]{1,2,3,4,5,4,3,4,5,6,7,8,9,10}){
    a.assistantDock.keyboard(size[2]*step/10,step/10f);layout(a.root,w,h);
    int pos=b.compose.getBottom();
    assertTrue("jump "+last+" to "+pos,Math.abs(pos-last)<=size[2]/10+4);last=pos;
    assertTrue("h="+h+" step="+step+" chat="+b.scroller.getHeight(),b.scroller.getHeight()>46);
   }
   idle(1500);assertEquals(0f,a.filters.getAlpha(),0);
   assertEquals("保留草稿",b.input.getText().toString());assertEquals(2,b.input.getSelectionStart());
   assertTrue(b.compose.getBottom()<=h-size[2]-12);
   if(w<h){
    a.assistantDock.performClick();idle(250);layout(a.root,w,h);
    assertEquals(1f,a.filters.getAlpha(),0);assertTrue(b.compose.getBottom()<a.filters.getTop());
   }
   a.assistantDock.keyboard(0,0);layout(a.root,w,h);
   assertEquals(origin,b.compose.getBottom());
  }
 }
 @Test public void keyboardDoesNotReopenDockAfterFastScroll()throws Exception{
  init(412,820);swipe(40,21);idle(220);layout(a.root,412,820);
  int top=b.compose.getTop();
  a.assistantDock.keyboard(11,.03f);layout(a.root,412,820);
  assertEquals(top-11,b.compose.getTop());assertEquals(0f,a.filters.getAlpha(),0);
  a.assistantDock.keyboard(340,1);idle(1600);assertEquals(0f,a.filters.getAlpha(),0);
 }
 @Test public void landscapeEveryPixelIsMonotone()throws Exception{
  init(800,320);layout(a.root,800,320);int last=b.compose.getBottom();
  for(int step=1;step<=202;step++){
   a.assistantDock.keyboard(step,step/202f);layout(a.root,800,320);
   int y=b.compose.getBottom();
   assertTrue("offset="+step+" old="+last+" new="+y,y<=last&&last-y<=2);last=y;
  }
 }
 @Test public void pageExitRestoresRailAndCancelsLateCallbacks()throws Exception{
  init(800,360);swipe(-40,20);idle(50);
  a.assistantDock.keyboard(224,1);layout(a.root,800,360);
  a.deck.open(4);layout(a.root,800,360);idle(1600);
  assertEquals(0,a.root.getPaddingBottom());assertEquals(View.INVISIBLE,a.assistantDock.getVisibility());
  assertEquals(1f,a.filters.getAlpha(),0);assertEquals(1f,a.filters.getScaleX(),0);
  assertEquals(0f,a.filters.getTranslationY(),0);
  assertEquals(originalMode,a.getWindow().getAttributes().softInputMode);
 }
 @Test public void tailFollowsResizeButOlderMessageKeepsPosition()throws Exception{
  init(412,820);
  b.scroller.scrollTo(0,9999);a.assistantDock.keyboard(284,1);layout(a.root,412,820);
  assertFalse(b.scroller.canScrollVertically(1));
  b.scroller.scrollTo(0,730);a.assistantDock.keyboard(0,0);layout(a.root,412,820);
  assertEquals(730,b.scroller.getScrollY());
 }
}
