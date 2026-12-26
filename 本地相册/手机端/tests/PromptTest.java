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
 PromptCard card(){
  idle();assertNotNull(m.activeCard);assertSame(m.root.getParent(),m.activeCard.getParent());assertEquals(View.VISIBLE,m.activeCard.getVisibility());return m.activeCard;
 }
 @Test public void wakePacketsAndLabelsMatchDesktop() throws Exception {
  String key="synthetic-device-test";
  assertEquals("a08a5b53e840",Wake.label(key));
  assertEquals("SGW1|192.168.4.2|192.168.4.1|1730421123|0123456789abcdef0123456789abcdef|3983d3dba22e9be744047d75086df8206d58ad3cf3c6839ae4dd37f92fc6a32c",new String(Wake.packet("192.168.4.2","192.168.4.1",key,1730421123L,
    "0123456789abcdef0123456789abcdef"),"US-ASCII"));
 }
 @Test public void passiveChecksAndOfflineViewsStayAsleep(){
  for(String path:new String[]{"ping","people","books","documents","places","batch/offline","wake/open"})
   assertFalse(path,Wake.needed(path));
  for(String path:new String[]{"media/one","share-image/test","upload-status","catalog","find?q=example","verify/start-v2"})
   assertTrue(path,Wake.needed(path));
 }
 @Test public void wirelessKeepsSwitchesAndCancelDoesNotMerge(){
  new Wireless(m).dialog();
  PromptCard d=card();
  ArrayList<CheckBox> boxes=new ArrayList<>();
  collect(d,boxes);
  assertEquals(3,boxes.size());
  for(CheckBox b:boxes)b.performClick();
  d.negative.performClick();idle();
  assertNull(m.activeCard);
  assertTrue(m.vault.pref.getBoolean("wifi.auto",false));
  assertFalse(m.vault.pref.getBoolean("wifi.noShots",true));
  assertFalse(m.vault.pref.getBoolean("wifi.noChat",true));
  new Wireless(m).dialog();
  assertSame(d,card());
  assertEquals("立即上传",d.positive.getText().toString());
  d.neutral.performClick();
  PromptCard confirm=card();
  assertNull(d.getParent());
  assertEquals("合并",confirm.positive.getText().toString());
  java.util.Map<String,?> before=m.vault.pref.getAll();
  confirm.negative.performClick();idle();
  assertNull(m.activeCard);assertEquals(before,m.vault.pref.getAll());
 }
 @Test public void validationDoesNotDismissEditors(){
  m.sceneDialog();PromptCard editor=card();
  editor.positive.performClick();assertSame(editor,card());
  editor.dismiss();m.spaceDialog();AlertDialog d=shown();
  d.getButton(-1).performClick();idle();assertTrue(d.isShowing());
  d.cancel();idle();assertNull(m.spacePopup);
 }
 @Test public void paletteFollowsManagementWithoutChangingPage(){
  m.manage();idle();
  for(boolean aurora:new boolean[]{true,false}){
   for(Appearance mode:new Appearance[]{Appearance.LIGHT,Appearance.DARK}){
    m.getSharedPreferences(Main.LOOK,0).edit().putBoolean("aurora",aurora).apply();
    m.switchSkin(mode);idle();
    new Wireless(m).dialog();PromptCard d=card();
    assertEquals(4,m.deck.slot);assertEquals(aurora,m.aurora);
    assertEquals(mode==Appearance.DARK,m.night);
    assertEquals(m.accentInk,d.positive.getCurrentTextColor());
    assertEquals(m.green,d.negative.getCurrentTextColor());
    m.onBackPressed();idle();assertNull(m.activeCard);assertEquals(4,m.deck.slot);
   }
  }
 }
 @Test public void reopenedBackupUsesCurrentValuesAndRestoresFocusScope(){
  m.manage();idle();
  int previous=m.root.getImportantForAccessibility(),focus=m.root.getDescendantFocusability();
  int children=((ViewGroup)m.root.getParent()).getChildCount();
  for(int i=0;i<10;i++){
   String text="report "+i;
   m.vault.pref.edit().putString("wifi.report",text).putBoolean("wifi.auto",i%2==0).apply();
   new Wireless(m).dialog();PromptCard c=card();
   assertEquals(text,m.backupPanel.status.getText().toString());
   assertEquals(i%2==0,m.backupPanel.auto.isChecked());
   assertEquals(View.IMPORTANT_FOR_ACCESSIBILITY_NO_HIDE_DESCENDANTS,m.root.getImportantForAccessibility());
   new Wireless(m).dialog();assertSame(c,m.activeCard);
   assertEquals(children+1,((ViewGroup)m.root.getParent()).getChildCount());
   c.performClick();assertNull(m.activeCard);
   assertEquals(previous,m.root.getImportantForAccessibility());
   assertEquals(focus,m.root.getDescendantFocusability());
  }
  m.releaseCards();assertNull(m.backupPanel);assertNull(m.closingCard);
  assertEquals(children,((ViewGroup)m.root.getParent()).getChildCount());
 }
 @Test public void gridOptionsAndSearchAreNotStale(){
  m.cols=3;m.tab=0;m.columnPicker();PromptCard grid=card();
  assertEquals(3,((Main.GridOption)grid.reveal).columns);
  grid.negative.performClick();m.columnPicker();assertSame(grid,card());
  grid.dismiss();m.cols=10;m.tab=4;m.columnPicker();assertNotSame(grid,card());
  assertEquals("10 列，已选",card().reveal.getContentDescription());
  card().dismiss();m.sceneDialog();PromptCard search=card();
  android.widget.EditText field=(android.widget.EditText)((ViewGroup)search.scroll.getChildAt(0)).getChildAt(0);
  field.setText("test");m.onBackPressed();m.sceneDialog();
  assertNotSame(search,card());
  field=(android.widget.EditText)((ViewGroup)card().scroll.getChildAt(0)).getChildAt(0);
  assertEquals("",field.getText().toString());
  m.releaseCards();assertNull(m.activeCard);
 }
 @Test public void overlaysAreLazyAndResetOnRecycle()throws Exception{
  java.util.ArrayList<Vault.Item> rows=new java.util.ArrayList<>();
  for(int i=1;i<=2;i++){
   String key=String.format(java.util.Locale.ROOT,"%032x",i);
   Vault.Item item=new Vault.Item(new org.json.JSONObject().put("id",key.substring(8)).put("tag",key)
    .put("version",key).put("name","sample"+i+".jpg").put("album","test").put("size",1)
    .put("date","2026-01-02 12:00:00").put("video",i==2).put("seconds",90));
   rows.add(item);
   m.cache.put(item.key(),android.graphics.Bitmap.createBitmap(24,24,android.graphics.Bitmap.Config.ARGB_8888));
  }
  m.vault.list=rows;m.filter();m.cols=3;
  Main.GridAdapter.PhotoCell c=(Main.GridAdapter.PhotoCell)m.adapter.bindCell(0,null,180);
  assertEquals(1,c.getChildCount());
  String tag=rows.get(1).tag;
  m.vault.pref.edit().putBoolean("keep."+tag,true).putBoolean("heart."+tag,true).apply();
  assertSame(c,m.adapter.bindCell(1,c,180));
  for(View v:new View[]{c.keep,c.play,c.star})assertEquals(View.VISIBLE,v.getVisibility());
  assertNull(c.check);
  m.selection.begin();c.performClick();assertTrue(m.selection.has(tag));
  c.overlay(rows.get(1),180);
  assertTrue(c.isSelected());assertEquals(View.VISIBLE,c.check.getVisibility());
  assertEquals(View.GONE,c.star.getVisibility());
  m.selection.end();
  m.adapter.bindCell(0,c,180);
  assertFalse(c.isSelected());assertEquals(1f,c.image.getAlpha(),0f);
  for(View v:new View[]{c.keep,c.play,c.star,c.check})assertEquals(View.GONE,v.getVisibility());
  assertEquals(rows.get(0).name,c.image.getContentDescription());
  assertEquals(5,c.getChildCount());
 }
 @Test public void changeThemeRetainsListAndRebindsRows(){
  View grid=m.grid,empty=m.grid.getEmptyView();
  m.manage();idle();
  m.switchSkin(m.night?Appearance.LIGHT:Appearance.DARK);idle();
  assertSame(grid,m.grid);assertNotSame(empty,m.grid.getEmptyView());
  assertSame(m.adapter,m.grid.getAdapter());assertEquals(4,m.deck.slot);
  assertNotNull(m.grid.getParent());
  m.deck.open(0);idle();assertEquals(0,m.deck.slot);
 }
 @Test public void columnScaleExposesAccessibleLabels(){
  Main.GridOption option=m.new GridOption();m.cols=4;
  option.bind(4);assertEquals("4 列，按日分组，已选",option.getContentDescription());
  option.bind(10);assertEquals("10 列，按月分组",option.getContentDescription());
  option.bind(20);assertEquals("20 列，按年分组",option.getContentDescription());
  assertTrue(option.stacked(90));
  m.tab=4;option.bind(4);assertEquals("4 列，已选",option.getContentDescription());
 }

 android.widget.Switch option(String label){
  android.widget.Switch found=findOption(card(),label);
  assertNotNull(found);return found;
 }
 android.widget.Switch findOption(View view,String name){
  if(view instanceof android.widget.Switch&&name.contentEquals(((android.widget.Switch)view).getText()))return (android.widget.Switch)view;
  if(view instanceof ViewGroup){
   ViewGroup g=(ViewGroup)view;
   for(int i=0;i<g.getChildCount();i++){
    android.widget.Switch result=findOption(g.getChildAt(i),name);
    if(result!=null)return result;
   }
  }
  return null;
 }
 @Test public void fixedPagesAndOptionalPreview(){
  m.manage();idle();m.pageSettings();
  for(String name:new String[]{"照片","相册","管理"})assertNull(findOption(card(),name));
  ViewGroup preview=(ViewGroup)((ViewGroup)card().scroll.getChildAt(0)).getChildAt(0);
  option("人物").performClick();((View)option("保留").getParent()).performClick();
  for(int i=0;i<6;i++)assertEquals(i==2||i==3?View.GONE:View.VISIBLE,preview.getChildAt(i).getVisibility());
  assertEquals(63,m.homePages);card().positive.performClick();idle();
  assertEquals(51,m.homePages);assertEquals(4,m.deck.slot);
  assertEquals(4,m.filters.getChildCount());assertTrue(m.destination(4).isSelected());
  m.destination(1).performClick();idle();assertEquals(1,m.deck.slot);
  m.destination(4).performClick();idle();assertEquals(4,m.deck.slot);
  m.pageSettings();card().neutral.performClick();card().negative.performClick();idle();
  assertEquals(51,m.homePages);
  m.pageSettings();card().neutral.performClick();card().positive.performClick();idle();
  assertEquals(63,m.homePages);assertEquals(6,m.filters.getChildCount());
 }
 @Test public void hideAiPersistAndRestoreWithoutLosingDraft(){
  m.deck.open(HomeSwipe.AI);idle();
  m.deck.assistant.input.setText("海边");
  m.manage();idle();m.pageSettings();
  ViewGroup preview=(ViewGroup)((ViewGroup)card().scroll.getChildAt(0)).getChildAt(0);
  assertTrue(option("AI").isChecked());
  option("AI").performClick();
  assertEquals(View.GONE,preview.getChildAt(4).getVisibility());
  assertEquals(View.VISIBLE,preview.getChildAt(5).getVisibility());
  card().negative.performClick();idle();
  assertTrue(m.visiblePage(HomeSwipe.AI));
  m.pageSettings();option("AI").performClick();card().positive.performClick();idle();
  assertEquals(31,m.homePages);assertEquals(4,m.deck.slot);
  assertEquals(View.GONE,m.assistantPick.getVisibility());
  assertEquals(4,HomeSwipe.target(3,-1,m.homePages));
  m.deck.open(HomeSwipe.AI);assertEquals(4,m.deck.slot);
  m.pageSettings();option("AI").performClick();card().positive.performClick();idle();
  m.destination(HomeSwipe.AI).performClick();idle();
  assertEquals("海边",m.deck.assistant.input.getText().toString());
  assertEquals(View.VISIBLE,m.assistantPick.getVisibility());
  m.manage();idle();m.savePages(19);
  m=Robolectric.buildActivity(Main.class).create().get();idle();
  assertEquals(19,m.homePages);assertEquals(3,m.filters.getChildCount());
  assertEquals(View.GONE,m.assistantPick.getVisibility());
  m.manage();idle();m.pageSettings();assertFalse(option("AI").isChecked());
  card().neutral.performClick();card().positive.performClick();idle();
  assertEquals(63,m.readPages());assertEquals(6,m.filters.getChildCount());
 }
 @Test public void hiddenAiKeepsStopAvailableUntilDone(){
  m.deck.open(HomeSwipe.AI);idle();
  AlbumAssistant job=m.deck.assistant;
  job.enabled(false);m.manage();idle();m.savePages(31);idle();
  assertTrue(job.busy);
  assertNotNull(m.deck.pages[4].findViewWithTag("stopHiddenAI"));
  job.enabled(true);idle();
  assertNull(m.deck.pages[4].findViewWithTag("stopHiddenAI"));
  job.waiting=true;job.enabled(true);idle();
  assertNotNull(m.deck.pages[4].findViewWithTag("stopHiddenAI"));
  job.waiting=false;job.enabled(true);idle();
  assertNull(m.deck.pages[4].findViewWithTag("stopHiddenAI"));
 }
 @Test public void legacySettingsRestoreFixedPagesAndDiscardHistory(){
  m.getSharedPreferences(Main.LOOK,0).edit().putInt("homePages",4).putInt("previousPages",8).commit();
  m=Robolectric.buildActivity(Main.class).create().get();idle();
  assertEquals(55,m.homePages);assertEquals(0,m.home());
  m.manage();idle();m.pageSettings();
  assertTrue(option("人物").isChecked());assertFalse(option("保留").isChecked());
  assertFalse(m.getSharedPreferences(Main.LOOK,0).contains("previousPages"));
  assertEquals(55,m.getSharedPreferences(Main.LOOK,0).getInt("homePages",-1));
  option("人物").performClick();option("保留").performClick();
  card().positive.performClick();idle();
  assertEquals(59,m.homePages);assertFalse(m.getSharedPreferences(Main.LOOK,0).contains("previousPages"));
  m=Robolectric.buildActivity(Main.class).create().get();idle();
  assertEquals(59,m.homePages);assertEquals(5,m.filters.getChildCount());
 }
 @Test public void everyLayoutHasValidTutorialAndHome(){
  for(int pages=1;pages<=63;pages++){
   m.manage();m.savePages(pages);m.deck.open(m.home());idle();
   int expected=pages|19;
   assertEquals(Integer.bitCount(expected),m.filters.getChildCount());
   assertTrue(m.visiblePage(m.deck.slot));
   assertEquals(expected,m.readPages());
   Main.Guide guide=m.new Guide();assertTrue(guide.tips.length>0);
   for(Main.Guide.Tip tip:guide.tips){
    if(!m.visiblePage(2))assertNotEquals("按人物浏览",tip.title);
    if(!m.visiblePage(3))assertNotEquals("取消保留",tip.title);
    if(tip.title.equals("按人物浏览")||tip.title.equals("取消保留"))
     assertNotNull(tip.target.get());
   }
   assertEquals(View.VISIBLE,m.filters.getVisibility());
  }
 }
 @Test public void oldPhoneClipUsesConvertedLengthAndSupportsSeeking() throws Exception {
  String key=String.format(java.util.Locale.ROOT,"%032x",1);
  Vault.Item x=new Vault.Item(new org.json.JSONObject().put("id",key.substring(8)).put("tag",key)
    .put("version",key).put("name","holiday.3Gp").put("album","test").put("size",2)
    .put("date","2006-01-02 12:00:00").put("video",true));
  for(String suffix:new String[]{"3Gp","3GPP","3g2","3gp2","3gpp2"}){
   x.name="holiday."+suffix;assertTrue(x.phoneMovie());
  }
  x.name="holiday.3gp.mp4";assertFalse(x.phoneMovie());
  x.name="holiday.3GP";x.video=false;assertFalse(x.phoneMovie());x.video=true;
  Vault.Video v=m.vault.new Video(x,new byte[]{1,2,3,4,5});
  byte[] b=new byte[5];assertEquals(5,v.getSize());
  assertEquals(2,v.readAt(3,b,1,4));assertEquals(4,b[1]);assertEquals(5,b[2]);
  assertEquals(-1,v.readAt(5,b,0,1));assertEquals(1,v.readAt(0,b,0,1));assertEquals(1,b[0]);
  v.close();assertEquals(-1,v.readAt(1,b,0,1));
  assertEquals(2,m.vault.new Video(x).getSize());
  m.vault.list=java.util.Collections.singletonList(x);m.filter();
  m.cache.put(x.key(),android.graphics.Bitmap.createBitmap(24,24,android.graphics.Bitmap.Config.ARGB_8888));
  m.show(0);idle();assertTrue(m.status.getText().toString().contains("长按"));
  m.playbackFailed(x,false);assertSame(x,m.retryClip);assertEquals("兼容播放",m.action.getText().toString());
  m.playbackFailed(x,true);assertNull(m.retryClip);assertEquals("播放视频",m.action.getText().toString());
  m.viewer.dismiss();idle();
 }
}
