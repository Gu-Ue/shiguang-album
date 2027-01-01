package org.shiguang.album;
import static org.junit.Assert.*;
import org.junit.Test;
import org.junit.runner.RunWith;
import org.robolectric.*;
import org.robolectric.annotation.*;
import org.json.JSONObject;
import android.os.*;
import android.view.*;
import android.widget.*;
import android.graphics.*;
import android.content.*;
import java.util.*;
import java.time.Duration;
@RunWith(RobolectricTestRunner.class)
@Config(sdk=33,manifest=Config.NONE,qualifiers="w412dp-h820dp-mdpi")
@LooperMode(LooperMode.Mode.PAUSED)
public class DocumentSelectionTest{
 static void idle(long ms){Shadows.shadowOf(Looper.getMainLooper()).idleFor(Duration.ofMillis(ms));}
 static void layout(View v,int w,int h){
  v.measure(View.MeasureSpec.makeMeasureSpec(w,1073741824),View.MeasureSpec.makeMeasureSpec(h,1073741824));
  v.layout(0,0,w,h);
 }
 static Main boot()throws Exception{
  Main a=Robolectric.buildActivity(Main.class).create().get();
  assertNotNull(a.vault);a.jobs.submit(()->{}).get(5,java.util.concurrent.TimeUnit.SECONDS);idle(50);
  return a;
 }
 static void seedSelection(Main a,int count)throws Exception{
  List<Vault.Item> photos=new ArrayList<>();
  for(int i=1;i<=count;i++)photos.add(new Vault.Item(new JSONObject()
    .put("id",String.format("%024d",i)).put("tag",String.format("%032d",i))
    .put("version","00000000000000000000000000000002").put("name","test"+i+".jpg")
    .put("size",800000).put("video",false).put("date","2025-10-25 08:30:00").put("album","照片")));
  a.vault.list=photos;a.filter();a.startSelection(0);
 }
 @Test public void previewKeepsSelectionWhenPagingAndReturning() throws Exception {
  Main a=boot();
  seedSelection(a,3);
  for(int n:new int[]{3,5,8,12})assertEquals(a.dp(1),a.gap(n));
  Main.GridAdapter.PhotoCell cell=(Main.GridAdapter.PhotoCell)a.adapter.bindCell(1,null,110);
  assertTrue(cell.expand.performClick());
  assertTrue(a.viewer.isShowing());assertEquals(1,a.at);
  assertFalse(a.viewerPick.isSelected());assertEquals(1,a.selection.count());
  a.viewerPick.performClick();assertTrue(a.viewerPick.isSelected());assertEquals(2,a.selection.count());
  a.display(2);assertFalse(a.viewerPick.isSelected());
  a.display(0);assertTrue(a.viewerPick.isSelected());
  a.viewer.dismiss();assertTrue(a.selection.active);assertEquals(2,a.selection.count());
  assertTrue(a.selection.has(a.shown.get(1).tag));
 }
 @Test public void fixedGuttersAndZoomInDenseRows() throws Exception {
  Main a=Robolectric.buildActivity(Main.class).setup().get();idle(100);
  seedSelection(a,25);
  a.featuredGrid=false;
  FrameLayout parent=new FrameLayout(a);
  a.addContentView(parent,new ViewGroup.LayoutParams(413,820));layout(parent,413,820);
  for(int cols:GridScale.STEPS){
   a.cols=cols;a.adapter.rebuild();
   ViewGroup strip=(ViewGroup)a.adapter.getView(1,null,parent);
   int w=413-a.grid.getPaddingLeft()-a.grid.getPaddingRight();
   int h=strip.getLayoutParams().height;parent.removeAllViews();parent.addView(strip,w,h);layout(strip,w,h);
   assertEquals(cols,strip.getChildCount());
   for(int k=1;k<cols;k++)assertEquals(a.dp(1),strip.getChildAt(k).getLeft()-strip.getChildAt(k-1).getRight());
   assertEquals(w,strip.getChildAt(cols-1).getRight());
   assertEquals(a.dp(1),strip.getHeight()-strip.getChildAt(0).getHeight());
   if(!GridScale.compact(cols))continue;
   Main.MiniTile tile=(Main.MiniTile)strip.getChildAt(1);
   long now=SystemClock.uptimeMillis();
   for(int action:new int[]{MotionEvent.ACTION_DOWN,MotionEvent.ACTION_UP}){
    MotionEvent e=MotionEvent.obtain(now,now+action*40,action,tile.getWidth()-3,3,0);
    try{tile.dispatchTouchEvent(e);}finally{e.recycle();}
   }
   idle(60);assertNotNull("cols="+cols+" attached="+tile.isAttachedToWindow()+" corner="+tile.previewTap+" count="+a.selection.count(),a.viewer);assertEquals(1,a.at);assertEquals(1,a.selection.count());
   a.viewer.dismiss();idle(60);
  }
 }
 @Test public void documentChangesRefreshKeepButtons() throws Exception {
  Main m=boot();
  Vault.Item item=new Vault.Item(new JSONObject()
   .put("id","000000000000000000000001").put("tag","00000000000000000000000000000001")
   .put("version","00000000000000000000000000000002").put("name","test.jpg")
   .put("size",800000).put("video",false).put("date","2025-10-25 08:30:00").put("album","照片"));
  m.vault.list=Collections.singletonList(item);
  m.docs.put(item.tag,1);m.filter();m.startSelection(-1);m.toggleItem(0);
  assertFalse(m.addKeep.isEnabled());assertTrue(m.removeKeep.isEnabled());
  m.vault.pref.edit().putBoolean("ordinary."+item.tag,true).commit();
  m.refreshShields();
  assertTrue(m.addKeep.isEnabled());assertFalse(m.removeKeep.isEnabled());
  m.vault.pref.edit().remove("ordinary."+item.tag).commit();
  m.refreshShields();
  assertFalse(m.addKeep.isEnabled());assertTrue(m.removeKeep.isEnabled());
 }
}
