package org.shiguang.album;

// Robolectric regression tests. Keep outside src/ and the plain JVM test loop.
import android.app.AlertDialog;
import android.os.Looper;
import android.view.View;
import android.view.ViewGroup;
import android.widget.CheckBox;
import java.util.ArrayList;
import java.util.concurrent.TimeUnit;
import org.junit.Before;
import org.junit.Test;
import org.junit.runner.RunWith;
import org.robolectric.Robolectric;
import org.robolectric.RobolectricTestRunner;
import org.robolectric.Shadows;
import org.robolectric.annotation.Config;
import org.robolectric.annotation.LooperMode;
import org.robolectric.shadows.ShadowDialog;
import static org.junit.Assert.*;

@RunWith(RobolectricTestRunner.class)
@Config(sdk=33,manifest=Config.NONE,qualifiers="w320dp-h550dp-mdpi")
@LooperMode(LooperMode.Mode.PAUSED)
public class PromptTest {
 Main m;
 void idle(){Shadows.shadowOf(Looper.getMainLooper()).idleFor(50,TimeUnit.MILLISECONDS);}
 @Before public void setup() throws Exception {
  m=Robolectric.buildActivity(Main.class).create().get();
  m.jobs.submit(()->{}).get(5,TimeUnit.SECONDS);
  idle();
 }
 AlertDialog shown(){
  idle();
  AlertDialog d=(AlertDialog)ShadowDialog.getLatestDialog();
  assertTrue(d.isShowing());
  return d;
 }
 void collect(View view,ArrayList<CheckBox> boxes){
  if(view instanceof CheckBox)boxes.add((CheckBox)view);
  if(view instanceof ViewGroup){
   ViewGroup g=(ViewGroup)view;
   for(int i=0;i<g.getChildCount();i++)collect(g.getChildAt(i),boxes);
  }
 }
 @Test public void wirelessKeepsSwitchesAndCancelDoesNotMerge(){
  new Wireless(m).dialog();
  AlertDialog d=shown();
  ArrayList<CheckBox> boxes=new ArrayList<>();
  collect(d.getWindow().getDecorView(),boxes);
  assertEquals(3,boxes.size());
  for(CheckBox b:boxes)b.performClick();
  d.getButton(-2).performClick();idle();
  assertFalse(d.isShowing());
  assertTrue(m.vault.pref.getBoolean("wifi.auto",false));
  assertFalse(m.vault.pref.getBoolean("wifi.noShots",true));
  assertFalse(m.vault.pref.getBoolean("wifi.noChat",true));
  new Wireless(m).dialog();
  d=shown();
  assertEquals("立即上传",d.getButton(-1).getText().toString());
  d.getButton(-3).performClick();
  AlertDialog confirm=shown();
  assertFalse(d.isShowing());
  assertEquals("合并",confirm.getButton(-1).getText().toString());
  java.util.Map<String,?> before=m.vault.pref.getAll();
  confirm.getButton(-2).performClick();idle();
  assertFalse(confirm.isShowing());assertEquals(before,m.vault.pref.getAll());
 }
 @Test public void validationDoesNotDismissEditors(){
  m.sceneDialog();AlertDialog d=shown();
  d.getButton(-1).performClick();idle();assertTrue(d.isShowing());
  d.dismiss();m.spaceDialog();d=shown();
  d.getButton(-1).performClick();idle();assertTrue(d.isShowing());
  d.cancel();idle();assertNull(m.spacePopup);
 }
 @Test public void paletteFollowsManagementWithoutChangingPage(){
  m.manage();idle();
  for(boolean aurora:new boolean[]{true,false}){
   for(Appearance mode:new Appearance[]{Appearance.LIGHT,Appearance.DARK}){
    m.getSharedPreferences(Main.LOOK,0).edit().putBoolean("aurora",aurora).apply();
    m.switchSkin(mode);idle();
    new Wireless(m).dialog();AlertDialog d=shown();
    assertEquals(4,m.deck.slot);assertEquals(aurora,m.aurora);
    assertEquals(mode==Appearance.DARK,m.night);
    assertEquals(m.accentInk,d.getButton(-1).getCurrentTextColor());
    assertEquals(m.green,d.getButton(-2).getCurrentTextColor());
    d.cancel();idle();assertEquals(4,m.deck.slot);
   }
  }
 }
}
