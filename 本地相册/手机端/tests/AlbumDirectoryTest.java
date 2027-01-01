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
public class AlbumDirectoryTest{
 static void idle(long ms){Shadows.shadowOf(Looper.getMainLooper()).idleFor(Duration.ofMillis(ms));}
 static void layout(View v,int w,int h){
  v.measure(View.MeasureSpec.makeMeasureSpec(w,1073741824),View.MeasureSpec.makeMeasureSpec(h,1073741824));
  v.layout(0,0,w,h);
 }
 static Main boot()throws Exception{
  Main a=Robolectric.buildActivity(Main.class).create().get();
  assertNotNull(a.vault);a.jobs.submit(()->{}).get(5,java.util.concurrent.TimeUnit.SECONDS);idle(50);
  ArrayList<Vault.Item> rows=new ArrayList<>();
  for(int j=0;j<32;j++){
   Vault.Item item=new Vault.Item(new JSONObject().put("id",String.format("%024x",j+1)).put("tag",String.format("%032x",j+1)).put("version",String.format("%032x",j+2)).put("name",j==3?"Screenshot_test.png":"test"+j+".jpg").put("size",800000+j).put("video",j==2).put("date","2025-10-"+(25-j/8)+" 08:30:00").put("album",j==3?"Pictures/Screenshots":"旅行/海岸"));
   rows.add(item);
   a.cache.put(item.key(),Bitmap.createBitmap(240,160,Bitmap.Config.ARGB_8888));
  }
  a.vault.list=rows;a.filter();layout(a.root,412,820);return a;
 }

 @Test public void rebindsOnlyIdleDirectoryAndDropsStalePictures() throws Exception {
  Main a=boot();
  a.deck.open(1);layout(a.root,412,820);
  Main.AlbumDirectory directory=a.deck.albums;
  TextView create=directory.body.findViewWithTag("albumCreate");
  TextView search=directory.body.findViewWithTag("toggleSearch");
  TextView more=directory.body.findViewWithTag("albumOptions");
  for(TextView v:new TextView[]{create,search,more}){
   assertTrue(v.isClickable());assertEquals(0,v.length());
   assertEquals(v.getContentDescription(),v.getTooltipText());
   assertEquals(v==create?a.green:a.headerInk(false),((Ui.Symbol)v.getCompoundDrawablesRelative()[0]).p.getColor());
   android.graphics.drawable.RippleDrawable bg=(android.graphics.drawable.RippleDrawable)v.getBackground();
   assertEquals(0,((android.graphics.drawable.GradientDrawable)bg.getDrawable(0)).getColor().getDefaultColor());
  }
  search.performClick();assertEquals("收起搜索",search.getTooltipText());
  search.performClick();assertEquals(a.headerInk(false),search.getCompoundDrawableTintList().getDefaultColor());
  assertEquals(2,directory.getCount());
  a.deck.open(0);
  Vault.Item screenshot=a.vault.list.get(3);
  a.vault.list=Collections.singletonList(screenshot);
  a.clearPreviews();a.deck.open(1);layout(a.root,412,820);
  assertSame(directory,a.deck.albums);
  assertEquals(1,directory.getCount());
  assertEquals(screenshot.album,directory.getItem(0));
  assertSame(screenshot,directory.covers.get(screenshot.album));
  assertFalse(directory.members.containsKey("旅行/海岸"));
  directory.input.setText("Screenshots");
  a.deck.invalidatePage(1);a.deck.prepare(1);
  assertNotSame(directory,a.deck.albums);
  assertEquals("Screenshots",a.deck.albums.input.getText().toString());
  assertEquals(1,a.deck.albums.getCount());
 }
 @Test public void membershipTracksCatalogReplacementAndSearch() throws Exception {
  Main a=boot();
  a.deck.open(1);layout(a.root,412,820);
  a.album="旅行/海岸";a.go(1);
  assertEquals(31,a.shown.size());
  assertSame(a.deck.albums.members.get(a.album),a.shown);
  a.setQuery("test10.jpg");assertEquals(1,a.shown.size());
  a.setQuery("");assertEquals(31,a.shown.size());
  a.vault.list=Collections.singletonList(a.vault.list.get(1));
  a.filter();assertEquals(1,a.shown.size());
  a.deck.invalidatePage(1);a.filter();assertEquals(1,a.shown.size());
 }
 @Test public void homeTitlesShareActionCenterEvenWithLargeText() throws Exception {
  Main a=boot();
  for(String label:new String[]{"我的相册","人物相册","相册管理"}){
   LinearLayout page=a.row(true);
   a.homeTitle(page,label);
   a.directoryAction(page,"search","搜索",()->{});
   a.directoryAction(page,"more","更多",()->{});
   LinearLayout bar=(LinearLayout)page.getChildAt(0);
   TextView title=(TextView)bar.getChildAt(0);
   for(int size:new int[]{22,26,44}){
    title.setTextSize(size);
    layout(page,320,600);
    assertEquals(Gravity.CENTER_VERTICAL,title.getGravity()&Gravity.VERTICAL_GRAVITY_MASK);
    assertTrue(title.getHeight()>=title.getLineHeight());
    for(int i=1;i<bar.getChildCount();i++){
     View icon=bar.getChildAt(i);
     assertEquals(title.getTop()+title.getBottom(),icon.getTop()+icon.getBottom(),1);
     assertTrue(title.getRight()<=icon.getLeft());
    }
   }
  }
 }
}
