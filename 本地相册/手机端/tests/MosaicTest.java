package org.shiguang.album;

import android.os.Looper;
import android.view.View;
import android.view.ViewGroup;
import java.util.ArrayList;
import java.util.concurrent.TimeUnit;
import org.json.JSONObject;
import org.junit.Before;
import org.junit.Test;
import org.junit.runner.RunWith;
import org.robolectric.Robolectric;
import org.robolectric.RobolectricTestRunner;
import org.robolectric.Shadows;
import org.robolectric.annotation.Config;
import org.robolectric.annotation.LooperMode;
import static org.junit.Assert.*;

@RunWith(RobolectricTestRunner.class)
@Config(sdk=33,manifest=Config.NONE,qualifiers="w360dp-h740dp-mdpi")
@LooperMode(LooperMode.Mode.PAUSED)
public class MosaicTest {
 Main m;
 Main.PinchGrid grid;
 ArrayList<Vault.Item> items=new ArrayList<>();
 void layout(){
  m.root.measure(View.MeasureSpec.makeMeasureSpec(360,View.MeasureSpec.EXACTLY),
                 View.MeasureSpec.makeMeasureSpec(740,View.MeasureSpec.EXACTLY));
  m.root.layout(0,0,360,740);
 }
 @Before public void boot()throws Exception{
  m=Robolectric.buildActivity(Main.class).create().get();
  m.jobs.submit(()->{}).get(5,TimeUnit.SECONDS);
  Shadows.shadowOf(Looper.getMainLooper()).idleFor(60,TimeUnit.MILLISECONDS);
  m.pausedPreviews=true;
  grid=(Main.PinchGrid)m.grid;
  int[] counts={8,1,2,3,5,17};
  for(int d=0;items.size()<5328;d++){
   String date=java.time.LocalDate.of(2025,10,18).minusDays(d).toString();
   for(int k=0;k<counts[d%6]&&items.size()<5328;k++){
    int j=items.size()+1;
    JSONObject row=new JSONObject().put("id",String.format("%024x",j)).put("tag",String.format("%032x",j))
     .put("size",2000).put("name","p"+j).put("date",date).put("album","A").put("video",j%11==0);
    if(j%5!=0)row.put("width",j%2==0?4000:640).put("height",j%3==0?720:3000);
    items.add(new Vault.Item(row));
   }
  }
  m.vault.list=items;m.filter();layout();
 }
 @Test public void orderBoundsAndScopes()throws Exception{
  assertEquals(Mosaic.GRID,m.adapter.style);
  for(int style=0;style<3;style++){
   m.changeLayout(style);layout();
   for(int cols:GridScale.STEPS){
    m.resizeGrid(cols,0,120);layout();
    assertEquals(cols<8?style:Mosaic.GRID,m.adapter.style);
    int next=0;
    Mosaic.Band band=new Mosaic.Band();
    for(Main.GridAdapter.DayRow row:m.adapter.rows){
     if(row.heading)continue;
     assertEquals(next,row.start);
     if(cols<8)band.arrange(style,items,row.start,row.end-row.start,cols,352,2);
     if(style==Mosaic.WATERFALL&&cols<8){
      assertTrue(row.end-row.start<=2*cols);
      java.util.Set<Integer> ends=new java.util.HashSet<>();
      for(int k=0;k<row.end-row.start;k++){
       if(band.top[k]+band.height[k]==band.size-2)assertTrue(ends.add(band.left[k]));
      }
      assertEquals(Math.min(cols,row.end-row.start),ends.size());
     }
     for(int i=row.start;i<row.end;i++){
      assertSame(items.get(next++),m.shown.get(i));
      assertSame(row,m.adapter.rows.get(m.adapter.photoRow(i)));
      if(cols>=8)continue;
      assertEquals(items.get(i).date,row.day);
      int a=i-row.start;
      assertTrue(band.left[a]>=0&&band.top[a]>=0&&band.width[a]>0&&band.height[a]>0);
      assertTrue(band.left[a]+band.width[a]<=352&&band.top[a]+band.height[a]<band.size);
      for(int b=0;b<a;b++)assertTrue(band.left[b]+band.width[b]<=band.left[a]
        ||band.left[a]+band.width[a]<=band.left[b]||band.top[b]+band.height[b]<=band.top[a]);
     }
    }
    assertEquals(5328,next);
   }
   m.resizeGrid(3,0,120);assertTrue(m.adapter.style!=Mosaic.GRID);
  }
  m.album="A";m.go(1);layout();assertEquals(Mosaic.GRID,m.adapter.style);
  m.changeLayout(Mosaic.MOSAIC);assertTrue(m.adapter.style!=Mosaic.GRID);
  m.changeLayout(Mosaic.GRID);assertEquals(Mosaic.GRID,m.adapter.style);
  m.go(0);layout();assertTrue(m.adapter.style!=Mosaic.GRID);
  assertEquals(Mosaic.WATERFALL,new Vault(m).pref.getInt("timelineLayout",-1));
  assertEquals(Mosaic.GRID,new Vault(m).pref.getInt("albumLayout",-1));
 }
 void visible(int index){
  layout();
  int row=m.adapter.photoRow(index);
  ViewGroup line=(ViewGroup)grid.getChildAt(row-grid.getFirstVisiblePosition());
  assertNotNull("row "+row+" first "+grid.getFirstVisiblePosition(),line);
  View cell=line.getChildAt(index-m.adapter.rows.get(row).start);
  assertSame(items.get(index),cell.getTag());
  assertTrue("top "+(line.getTop()+cell.getTop()),line.getTop()+cell.getTop()>=grid.getPaddingTop()+32);
  assertTrue(line.getTop()+cell.getBottom()<=grid.getHeight()-grid.getPaddingBottom()+1);
  assertEquals(index,grid.hit(line.getLeft()+cell.getLeft()+cell.getWidth()/2f,
                              line.getTop()+cell.getTop()+cell.getHeight()/2f));
 }
 @Test public void hitRangeReturnAndZoom(){
  m.changeLayout(Mosaic.MOSAIC);layout();
  for(int i:new int[]{0,1,2})visible(i);
  grid.beginDrag(0);layout();
  ViewGroup line=(ViewGroup)grid.getChildAt(m.adapter.photoRow(2)-grid.getFirstVisiblePosition());
  View last=line.getChildAt(2);
  grid.dragX=line.getLeft()+last.getLeft()+last.getWidth()/2;
  grid.dragY=line.getTop()+last.getTop()+last.getHeight()/2;
  grid.updateRange();grid.endDrag(false);
  assertEquals(3,m.selection.count());
  for(int i=0;i<3;i++)assertTrue(m.selection.has(items.get(i).tag));
  m.changeLayout(Mosaic.GRID);m.changeLayout(Mosaic.MOSAIC);layout();
  assertEquals(3,m.selection.count());
  m.stopSelection();layout();
  for(int style=0;style<3;style++){
   m.changeLayout(style);layout();
   for(int i:new int[]{2664,5327,0}){
    m.revealPhoto(i);visible(i);
    m.resizeGrid(5,i,300);visible(i);
    m.resizeGrid(3,i,300);visible(i);
   }
  }
 }
 @Test public void reloadAndMonthJump(){
  for(int style=0;style<3;style++){
   m.changeLayout(style);layout();
   m.revealPhoto(2664);layout();
   Main.GridAnchor before=m.gridAnchor();
   assertNotNull(before);
   int i=before.index;
   items.get(i).width=900;items.get(i).height=200;
   m.reloadPreviews();visible(i);
   int target=m.months.offsets.get(3);
   grid.setSelectionFromTop(m.adapter.rowAt(target),0);
   visible(target);
  }
 }
 @Test public void monthFloatHidesAndDoesNotBlockGrid(){
  layout(); MonthRail r=m.months;
  assertTrue(r.offsets.size()>3);assertFalse(r.revealed);
  android.view.MotionEvent e=android.view.MotionEvent.obtain(1,1,0,r.getWidth()-8,r.y(3),0);
  assertFalse(r.onTouchEvent(e));r.scroll(true);assertTrue(r.revealed);
  assertTrue(r.onTouchEvent(e));assertEquals(3,r.index);
  e.setAction(3);r.onTouchEvent(e);e.recycle();
  assertFalse(r.sliding);Shadows.shadowOf(Looper.getMainLooper()).idleFor(1200,TimeUnit.MILLISECONDS);
  assertFalse(r.revealed);
  r.scroll(true);r.reset();assertFalse(r.revealed);
 }
}
