package org.shiguang.album;

import android.os.Looper;
import java.util.Collections;
import java.util.concurrent.TimeUnit;
import org.json.JSONObject;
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
public class EnhancedTest {
 @Test public void savedThumbnailHasOwnCacheAndViewerDefaultsToIt()throws Exception{
  Main m=Robolectric.buildActivity(Main.class).create().get();
  m.jobs.submit(()->{}).get(5,TimeUnit.SECONDS);
  Shadows.shadowOf(Looper.getMainLooper()).idleFor(60,TimeUnit.MILLISECONDS);
  m.pausedPreviews=true;
  String hex=String.join("",Collections.nCopies(32,"a"));
  JSONObject row=new JSONObject().put("id",hex.substring(8)).put("tag",hex).put("version",hex)
   .put("name","view.png").put("date","2025-10-20").put("video",false).put("album","A").put("size",2300);
  Vault.Item original=new Vault.Item(row);
  Vault.Item linked=new Vault.Item(row.put("enhanced",hex+"-basic"));
  assertEquals(original.key(),linked.key());
  assertNotEquals(m.vault.small(original),m.vault.small(linked));
  m.vault.list=Collections.singletonList(linked);
  m.filter();m.show(0);
  assertTrue(m.nextEnhanced);
  assertEquals("查看增强版",m.action.getText().toString());
  m.nextEnhanced=false;m.caption();
  assertTrue(m.nextEnhanced);
  m.viewer.dismiss();
 }
}
