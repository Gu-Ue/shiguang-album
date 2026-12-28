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
 @Test public void dateDoesNotRevealTheRowsBehindIt() throws Exception {
  Main a=boot();
  Vault.Item item=new Vault.Item(new JSONObject()
   .put("id","000000000000000000000001").put("tag","00000000000000000000000000000001")
   .put("version","00000000000000000000000000000002").put("name","test.jpg")
   .put("size",800000).put("video",false).put("date","2025-10-25 08:30:00").put("album","照片"));
  a.vault.list=Collections.singletonList(item);
  a.filter();
  layout(a.root,412,820);
  a.pinned.setVisibility(View.GONE);
  assertEquals(32,a.visibleRowsTop());
  layout(a.pinned,412,52);
  a.pinned.setVisibility(View.VISIBLE);
  a.pinned.setTranslationY(0);
  assertEquals(84,a.visibleRowsTop());
  a.pinned.setTranslationY(-15);
  assertEquals(69,a.visibleRowsTop());
  a.pinned.setTranslationY(-52);
  assertEquals(32,a.visibleRowsTop());
  a.startSelection(-1);
  assertEquals(0,a.visibleRowsTop());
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
}
