package org.shiguang.album;
import static org.junit.Assert.*;
import static org.shiguang.album.DocumentSelectionTest.*;
import org.junit.Test;
import org.junit.runner.RunWith;
import org.robolectric.*;
import org.robolectric.annotation.*;
import android.view.*;
import android.widget.*;
@RunWith(RobolectricTestRunner.class)
@Config(sdk=33,manifest=Config.NONE,qualifiers="w320dp-h640dp-mdpi")
@LooperMode(LooperMode.Mode.PAUSED)
public class ViewerBarTest{
 static void centered(View button,ViewGroup row){
  assertTrue(Math.abs(button.getRight()+button.getLeft()-row.getWidth())<=2);
  assertTrue(button.getWidth()>=48);assertTrue(button.getHeight()>=48);
  for(int i=0;i<row.getChildCount();i++){
   View v=row.getChildAt(i);
   assertTrue(v.getRight()<=row.getWidth());
   assertNotEquals("上一项",v.getContentDescription());
   assertNotEquals("下一项",v.getContentDescription());
  }
 }
 @Test public void collapsedThenOpenedAndReturned()throws Exception{
  Main a=boot();seedSelection(a,9);a.show(1);
  layout(a.viewerBody,320,640);
  assertEquals(View.GONE,a.film.getVisibility());assertEquals(0,a.film.getChildCount());
  centered(a.action,a.viewerNav);assertEquals(0,a.action.getLayout().getEllipsisCount(0));
  assertTrue(a.heartButton.getRight()<a.action.getLeft());
  assertTrue(a.action.getRight()<a.filmButton.getLeft());
  a.filmButton.performClick();layout(a.viewerBody,320,640);
  assertEquals(5,a.film.getChildCount());assertTrue(a.filmButton.isSelected());
  assertTrue(a.film.getBottom()+8<=a.viewerDock.getTop());
  a.film.getChildAt(3).performClick();assertEquals(3,a.at);
  assertEquals(1,a.selection.count());
  a.filmButton.performClick();assertFalse(a.filmButton.isSelected());
  assertEquals(View.GONE,a.film.getVisibility());a.viewer.dismiss();
 }
 @Test public void videoSharesActionsAndReleasesOnReturn()throws Exception{
  Main a=boot();seedSelection(a,9);a.show(1);
  a.stage.clearPages();a.playbackBar(a.epoch);
  layout(a.viewerBody,320,640);centered(a.pause,a.viewerNav);
  assertTrue(a.controls.getBottom()<=a.viewerNav.getTop());
  assertTrue(a.timeline.getWidth()>100);
  assertEquals("开启声音",a.audio.getContentDescription());
  a.soundState(true);assertEquals("静音",a.audio.getContentDescription());
  a.elapsedTime(66000);assertEquals("1:06",a.elapsed.getText().toString());
  a.filmButton.performClick();assertEquals(View.VISIBLE,a.film.getVisibility());
  a.firstFrame.performClick();assertEquals(1,a.viewerDock.getChildCount());
  assertNull(a.controls);assertSame(a.viewerNav,a.action.getParent());
  assertEquals("已选 1 项",a.details.getText().toString());
  a.viewer.dismiss();
 }
 @Test public void singleItemDoesNotOfferFilm()throws Exception{
  Main a=boot();seedSelection(a,1);a.show(0);
  layout(a.viewerBody,320,640);
  assertEquals(View.INVISIBLE,a.filmButton.getVisibility());
  centered(a.action,a.viewerNav);a.viewer.dismiss();
 }
 @Test public void previewTipFadesWithoutMovingDock()throws Exception{
  Main a=boot();seedSelection(a,9);a.show(1);
  a.loadingMessage("正在连接电脑…");idle(3800);
  assertTrue(a.status.icon.isShown());assertEquals("hintBusy",a.status.glyph);assertNull(a.status.getBackground());
  a.previewHint(false);layout(a.viewerBody,320,640);
  int y=a.viewerBottom.getTop()+a.viewerDock.getTop();
  assertTrue(a.status.icon.isShown());assertEquals("hintZoom",a.status.glyph);assertNull(a.status.icon.getAnimation());
  assertEquals("原图预览，双指或双击缩放",a.status.getText().toString());
  idle(2400);assertTrue(a.status.isShown());idle(700);
  layout(a.viewerBody,320,640);assertEquals(View.GONE,a.status.getVisibility());
  assertEquals(y,a.viewerBottom.getTop()+a.viewerDock.getTop());a.viewer.dismiss();
 }
 @Test public void replacingTipCancelsPendingAndRunningFades()throws Exception{
  Main a=boot();seedSelection(a,9);a.show(1);
  a.previewHint(false);idle(1800);a.previewHint(true);idle(1000);
  assertTrue(a.status.isShown());assertTrue(a.status.getText().toString().startsWith("增强版"));
  idle(1660);a.loadingMessage("正在连接电脑…");idle(3300);
  assertTrue(a.status.icon.isShown());assertEquals("hintBusy",a.status.glyph);assertEquals(1f,a.status.getAlpha(),0f);
  a.previewHint(false);idle(2400);a.message("读取失败");idle(3100);
  assertTrue(a.status.isShown());assertEquals("读取失败",a.status.getText().toString());a.viewer.dismiss();
 }
 @Test public void leavingPhotoCancelsPreviewTip()throws Exception{
  Main a=boot();seedSelection(a,9);a.show(1);
  a.previewHint(false);idle(1200);a.display(2);idle(100);assertFalse(a.status.isShown());
  a.previewHint(false);a.viewer.dismiss();idle(300);assertNull(a.status);
  a.show(2);a.loadingMessage("正在连接电脑…");idle(3500);
  assertTrue(a.status.icon.isShown());assertEquals("hintBusy",a.status.glyph);a.viewer.dismiss();
 }
}
