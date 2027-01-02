package org.shiguang.album;

import static org.junit.Assert.*;
import static org.shiguang.album.DocumentSelectionTest.*;
import android.graphics.drawable.*;
import android.os.SystemClock;
import android.view.*;
import org.junit.Test;
import org.junit.runner.RunWith;
import org.robolectric.RobolectricTestRunner;
import org.robolectric.annotation.*;

@RunWith(RobolectricTestRunner.class)
@Config(sdk=33,manifest=Config.NONE,qualifiers="w412dp-h820dp-mdpi")
@LooperMode(LooperMode.Mode.PAUSED)
public class HomeSurfaceTest {
 private void gesture(Main a,int from,int to,boolean cancel,int w,int h){
  HomeDeck d=a.deck;
  d.open(from);layout(a.root,w,h);
  Drawable surface=a.root.getBackground();
  assertNotNull(surface);
  assertEquals(a.frost,surface instanceof BitmapDrawable);
  long now=SystemClock.uptimeMillis();
  boolean forward=HomeSwipe.position(a.homePages,from)<HomeSwipe.position(a.homePages,to);
  float x=w*(forward?.8f:.2f), y=h*.4f,dx=w*(forward?-.55f:.55f);
  MotionEvent down=MotionEvent.obtain(now,now,MotionEvent.ACTION_DOWN,x,y,0);
  MotionEvent move=MotionEvent.obtain(now,now+140,MotionEvent.ACTION_MOVE,x+dx,y,0);
  MotionEvent end=MotionEvent.obtain(now,now+175,cancel?MotionEvent.ACTION_CANCEL:MotionEvent.ACTION_UP,x+dx,y,0);
  try{
   d.onInterceptTouchEvent(down);
   assertTrue(from+" -> "+to,d.onInterceptTouchEvent(move));
   layout(a.root,w,h);
   for(int i:new int[]{from,to}){
    View v=d.pages[i];assertTrue(v.getVisibility()==View.VISIBLE);
    assertTrue("full-page surface on "+i,v.getBackground()==null ||
     (v==d.timeline && v.getBackground() instanceof Main.HeaderPhotos));
   }
   assertSame(surface,a.root.getBackground());
   assertEquals(0f,a.root.getTranslationX(),0f);
   assertEquals(0f,d.getTranslationX(),0f);
   assertEquals(0f,a.filters.getTranslationX(),0f);
   if(Motion.enabled()){
    assertEquals(dx,d.pages[from].getTranslationX(),1f);
    assertEquals(dx+(forward?w:-w),d.pages[to].getTranslationX(),1f);
   }
   d.onTouchEvent(end);idle(550);
   assertEquals(cancel?from:to,d.slot);
   assertEquals(0f,d.pages[d.slot].getTranslationX(),0f);
   assertSame(surface,a.root.getBackground());
  }finally{down.recycle();move.recycle();end.recycle();}
 }
 private void verify(int w,int h)throws Exception{
  Main a=boot();seedSelection(a,24);a.stopSelection();
  for(int theme=0;theme<3;theme++)for(boolean night:new boolean[]{false,true}){
   a.getSharedPreferences(Main.LOOK,0).edit().putBoolean("aurora",theme==1)
    .putBoolean("frost",theme==2).commit();
   a.switchSkin(night?Appearance.DARK:Appearance.LIGHT);
   idle(550);layout(a.root,w,h);
   assertEquals(night,a.night);assertEquals(theme==1,a.aurora);assertEquals(theme==2,a.frost);
   int[] order=HomeSwipe.ORDER;
   for(int i=1;i<order.length;i++)gesture(a,order[i-1],order[i],false,w,h);
   for(int i=order.length-1;i>0;i--)gesture(a,order[i],order[i-1],true,w,h);
  }
 }
 @Test public void portrait()throws Exception{verify(412,820);}
 @Test @Config(qualifiers="w800dp-h360dp-land-mdpi")
 public void landscape()throws Exception{verify(800,360);}
}
