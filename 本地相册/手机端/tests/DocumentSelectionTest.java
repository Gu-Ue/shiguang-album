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
