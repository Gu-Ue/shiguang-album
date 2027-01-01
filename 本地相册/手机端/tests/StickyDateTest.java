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
public class StickyDateTest{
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
 @Test public void photosStartAtTheFadeRatherThanBelowTheDate() throws Exception {
  Main a=boot();
  Vault.Item item=new Vault.Item(new JSONObject()
   .put("id","000000000000000000000001").put("tag","00000000000000000000000000000001")
   .put("version","00000000000000000000000000000002").put("name","test.jpg")
   .put("size",800000).put("video",false).put("date","2025-10-25 08:30:00").put("album","照片"));
  a.vault.list=Collections.singletonList(item);
  a.filter();
  layout(a.root,412,820);
  a.photoHeader=false;
  a.pinned.setVisibility(View.GONE);
  assertEquals(32,a.photoEdge());
  layout(a.pinned,412,52);
  a.pinned.setVisibility(View.VISIBLE);
  a.pinned.setTranslationY(0);
  assertEquals(32,a.photoEdge());
  a.pinned.setTranslationY(-15);
  assertEquals(32,a.photoEdge());
  a.pinned.setTranslationY(-52);
  assertEquals(32,a.photoEdge());
  a.photoHeader=true;
  assertEquals(44,a.photoEdge());
  a.startSelection(-1);
  assertEquals(0,a.photoEdge());
 }
 @Test public void gradientStillCoversThePhotoEdgeWhenTheDateFades() throws Exception {
  Main a=boot();
  a.photoHeader=false;
  layout(a.pinned,412,42);
  a.pinned.setVisibility(View.VISIBLE);
  Main.Mist shade=(Main.Mist)a.grid.getForeground();
  shade.setBounds(0,0,412,180);
  shade.draw(new Canvas());
  assertEquals(a.photoEdge(),shade.date.getBounds().top);
  assertEquals(88,shade.date.getBounds().bottom);
  assertEquals(255,shade.date.getAlpha());
  a.pinned.setTranslationY(-18);
  a.pinned.setAlpha(0f);
  shade.draw(new Canvas());
  assertEquals(255,shade.date.getAlpha());
  assertEquals(a.photoEdge(),shade.date.getBounds().top);
  assertEquals(62,shade.date.getBounds().bottom);
 }
 @Test public void dateTransitionUsesTextPositionAcrossDifferentHeadingPaddings() throws Exception {
  Main a=boot();
  View row=new View(a);
  row.setPadding(12,17,12,9);
  row.layout(0,21,412,70);
  assertEquals(32,a.dateAnchor(row));
  row.setPadding(12,6,12,9);
  row.layout(0,32,412,70);
  assertEquals(32,a.dateAnchor(row));
 }
 static Main timeline(boolean frost,boolean aurora,boolean dark)throws Exception{
  RuntimeEnvironment.getApplication().getSharedPreferences(Main.LOOK,0).edit()
   .putBoolean("frost",frost).putBoolean("aurora",aurora).putString("mode",dark?"dark":"light").commit();
  Main a=boot();
  List<Vault.Item> photos=new ArrayList<>();
  for(int i=1;i<=18;i++){
   Vault.Item item=new Vault.Item(new JSONObject().put("id",String.format("%024x",i))
    .put("tag",String.format("%032x",i)).put("version",String.format("%032x",i+1))
    .put("name","view"+i+".jpg").put("size",800000).put("video",false)
    .put("date",i<=6?"2025-07-18 08:00:00":"2025-07-17 08:00:00").put("album","旅行"));
   photos.add(item);
   a.cache.put(item.key(),Bitmap.createBitmap(60,48,Bitmap.Config.ARGB_8888));
  }
  a.vault.list=photos;a.filter();layout(a.root,412,820);layout(a.root,412,820);
  assertTrue(a.photoHeader);assertEquals(dark,a.night);assertEquals(frost,a.frost);assertEquals(aurora,a.aurora);
  return a;
 }
 static void checkHeader(Main a){
  assertEquals(a.dp(23),a.heading.getTextSize(),.1f);
  assertEquals(a.coverSearch.getRight(),a.coverFilter.getLeft());
  assertEquals(a.coverFilter.getRight(),a.chooseButton.getLeft());
  for(View button:new View[]{a.coverSearch,a.coverFilter,a.chooseButton}){
   assertEquals(a.dp(44),button.getWidth());
   assertEquals(a.dp(46),button.getHeight());
   assertEquals(button.getContentDescription(),button.getTooltipText());
   assertTrue(button.isClickable());
   assertEquals(0,((TextView)button).length());
   assertNotNull(((TextView)button).getCompoundDrawablesRelative()[0]);
   android.graphics.drawable.RippleDrawable ripple=(android.graphics.drawable.RippleDrawable)button.getBackground();
   assertEquals(android.graphics.Color.TRANSPARENT,((android.graphics.drawable.GradientDrawable)ripple.getDrawable(0)).getColor().getDefaultColor());
   Ui.Symbol symbol=(Ui.Symbol)((TextView)button).getCompoundDrawablesRelative()[0];
   assertEquals(button==a.chooseButton?a.green:a.frost?a.muted:a.fg,symbol.p.getColor());
  }
 }
 static void checkDaylight(Main a){
  Main.HeaderPhotos cover=(Main.HeaderPhotos)a.deck.timeline.getBackground();
  assertEquals(a.fg,a.heading.getCurrentTextColor());
  checkHeader(a);
  assertNotNull(cover.mask.getShader());
  assertNotNull(cover.haze);

  assertEquals(12,a.grid.getLeft());assertEquals(12,412-a.grid.getRight());
  cover.setBounds(0,0,412,820);cover.draw(new Canvas());
  assertEquals(a.bg,cover.daylight.getColors()[0]);
  int[] colors=cover.daylight.getColors();
  assertEquals(a.daylightEdge(),colors[colors.length-1]);
  assertEquals(a.daylightEdge(),cover.tail.getColors()[0]);
  assertEquals(a.daylightEdge(),((Main.Mist)a.grid.getForeground()).softDate.getColors()[0]);
  a.pinned.setVisibility(View.VISIBLE);
  assertEquals(a.head.getHeight()+a.strip.getHeight()-a.summaryInset()+a.photoEdge(),
      cover.daylight.getBounds().bottom);
  assertEquals(a.bg,((Main.Mist)a.grid.getForeground()).date.getColors()[0]);
  a.pinned.setVisibility(View.GONE);
 }
 @Test public void auroraDaylightAndMosaicCorners()throws Exception{
  Main a=timeline(false,true,false);checkDaylight(a);
  a.changeLayout(Mosaic.MOSAIC);layout(a.root,412,820);layout(a.root,412,820);
  assertEquals(3,a.adapter.rows.get(1).end);
  assertTrue(a.grid.getChildAt(1).getClipToOutline());
  assertTrue(a.grid.getChildAt(2).getClipToOutline());
  assertFalse(a.grid.getChildAt(3).getClipToOutline());
  ViewGroup line=(ViewGroup)a.grid.getChildAt(1);
  assertEquals(3,line.getChildCount());
  for(int i=0;i<3;i++){
   View cell=line.getChildAt(i);
   assertFalse(cell.getClipToOutline());
   assertTrue(cell.getRight()<=line.getWidth());
   assertEquals(i,((Main.PinchGrid)a.grid).hit(line.getLeft()+cell.getLeft()+cell.getWidth()/2f,
     line.getTop()+cell.getTop()+cell.getHeight()/2f));
  }
 }
 @Test public void frostDaylightAndSymmetricOverviewCorners()throws Exception{
  Main a=timeline(true,false,false);checkDaylight(a);
  for(int count:new int[]{8,10,12,16,20,8}){
   a.resizeGrid(count,0,-1);layout(a.root,412,820);layout(a.root,412,820);
   assertEquals(400,a.grid.getWidth());assertEquals(6,a.grid.getLeft());assertEquals(406,a.grid.getRight());
   assertTrue(a.grid.getChildAt(1).getClipToOutline());
   assertTrue(a.grid.getChildAt(a.adapter.getCount()-1).getClipToOutline());
  }
  a.resizeGrid(3,0,-1);layout(a.root,412,820);layout(a.root,412,820);
  assertEquals(388,a.grid.getWidth());assertTrue(a.grid.getChildAt(1).getClipToOutline());
 }
 @Test public void eightColumnsClipOnlyOuterEdgesAndKeepLastTileTappable()throws Exception{
  Main a=timeline(false,true,false);
  a.resizeGrid(8,0,-1);layout(a.root,412,820);layout(a.root,412,820);
  ViewGroup first=(ViewGroup)a.grid.getChildAt(1),last=(ViewGroup)a.grid.getChildAt(3);
  assertFalse(a.grid.getChildAt(2).getClipToOutline());
  assertEquals(8,first.getChildCount());assertEquals(2,last.getChildCount());
  Outline path=new Outline();Rect rect=new Rect();
  first.getOutlineProvider().getOutline(first,path);
  assertEquals(8f,path.getRadius(),0f);assertTrue(path.getRect(rect));
  assertEquals(first.getWidth(),rect.right);assertTrue(rect.bottom>first.getHeight());
  last.getOutlineProvider().getOutline(last,path);
  assertTrue(path.getRect(rect));assertTrue(rect.top<0);
  View tile=last.getChildAt(1);
  assertEquals(tile.getRight(),rect.right);assertEquals(tile.getBottom(),rect.bottom);
  assertEquals(17,((Main.PinchGrid)a.grid).hit(tile.getLeft()+tile.getWidth()/2f,
    last.getTop()+tile.getTop()+tile.getHeight()/2f));
 }
 @Test public void classicUsesOnlyUnmaskedPreviews()throws Exception{
  Main a=timeline(false,false,false);checkDaylight(a);
  Main.HeaderPhotos cover=(Main.HeaderPhotos)a.deck.timeline.getBackground();
  a.maskDocuments=true;
  Vault.Item first=a.shown.get(0);
  Bitmap tiny=a.cache.remove(first.key());
  a.microTiles.put(first.key(),tiny);
  assertSame(tiny,cover.dayPreview());
  for(int i=0;i<6;i++)a.docs.put(a.shown.get(i).tag,1);
  // Never borrow a thumbnail from tomorrow if all of today's images are hidden.
  assertNull(cover.dayPreview());
  cover.draw(new Canvas());
  assertEquals(0,cover.sampled);
 }
 @Test public void groupShapeSwitchReusesRowsAndPersists()throws Exception{
  Main a=timeline(true,false,true);
  LinearLayout bar=a.shapePicker();layout(bar,300,54);
  View first=a.grid.getChildAt(1);
  assertTrue(first.getClipToOutline());
  assertTrue(bar.getChildAt(0).isSelected());
  int y=first.getTop();
  bar.getChildAt(1).performClick();
  assertTrue(bar.getChildAt(1).isSelected());
  assertFalse(a.vault.pref.getBoolean("roundGroups",true));
  assertFalse(first.getClipToOutline());assertEquals(y,first.getTop());
  a.resizeGrid(8,0,-1);layout(a.root,412,820);layout(a.root,412,820);
  assertFalse(a.grid.getChildAt(1).getClipToOutline());
  assertFalse(a.grid.getChildAt(3).getClipToOutline());
  assertEquals(400,a.grid.getWidth());
  bar.getChildAt(0).performClick();
  assertTrue(a.grid.getChildAt(1).getClipToOutline());assertTrue(a.grid.getChildAt(3).getClipToOutline());
  assertFalse(a.grid.getChildAt(2).getClipToOutline());
  assertTrue(a.vault.pref.getBoolean("roundGroups",false));
 }
 static void checkDark(Main a){
  assertEquals(a.white,a.heading.getCurrentTextColor());
  checkHeader(a);
  assertNull(((Main.HeaderPhotos)a.deck.timeline.getBackground()).wash);
  assertEquals(388,a.grid.getWidth());
  assertEquals(12,a.grid.getLeft());
  assertTrue(a.grid.getChildAt(1).getClipToOutline());
  assertFalse(((ViewGroup)a.grid.getChildAt(1)).getChildAt(0).getClipToOutline());
  for(int n:new int[]{8,10,12,16,20,3}){
   a.resizeGrid(n,0,-1);layout(a.root,412,820);layout(a.root,412,820);
   int inset=n==3?12:6;
   assertEquals(inset,a.grid.getLeft());assertEquals(412-inset,a.grid.getRight());
   View first=a.grid.getChildAt(1);
   assertTrue(first.getClipToOutline());
   Outline outline=new Outline();first.getOutlineProvider().getOutline(first,outline);
   assertEquals(n==3?16f:8f,outline.getRadius(),0f);
   assertTrue(a.adapter.getView(a.adapter.getCount()-1,null,a.grid).getClipToOutline());
   if(n==8)assertFalse(a.grid.getChildAt(2).getClipToOutline());
  }
 }
 @Test public void darkAuroraGroupedCorners()throws Exception{checkDark(timeline(false,true,true));}
 @Test public void darkFrostGroupedCorners()throws Exception{checkDark(timeline(true,false,true));}
 @Test public void darkClassicGroupedCorners()throws Exception{checkDark(timeline(false,false,true));}
}
