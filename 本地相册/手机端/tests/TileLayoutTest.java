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
public class TileLayoutTest{
 static void idle(long ms){Shadows.shadowOf(Looper.getMainLooper()).idleFor(Duration.ofMillis(ms));}
 static void layout(View v,int w,int h){
  v.measure(View.MeasureSpec.makeMeasureSpec(w,1073741824),View.MeasureSpec.makeMeasureSpec(h,1073741824));
  v.layout(0,0,w,h);
 }

 @Test public void respectsResizeAndAspect(){
  android.content.Context context=RuntimeEnvironment.getApplication();
  FrameLayout cell=new FrameLayout(context);
  Motion.PreviewImage image=new Motion.PreviewImage(context);
  cell.addView(image);
  image.setScaleType(ImageView.ScaleType.CENTER_CROP);
  layout(cell,180,180);
  assertTrue(image.isLaidOut());assertFalse(cell.isLayoutRequested());
  Bitmap landscape=Bitmap.createBitmap(480,240,Bitmap.Config.ARGB_8888);
  Bitmap portrait=Bitmap.createBitmap(240,480,Bitmap.Config.ARGB_8888);
  image.arrived(landscape);
  assertFalse(cell.isLayoutRequested());
  RectF area=new RectF(0,0,480,240);
  image.getImageMatrix().mapRect(area);
  assertEquals(-90,area.left,.1f);assertEquals(0,area.top,.1f);
  image.arrived(portrait);
  area.set(0,0,240,480);image.getImageMatrix().mapRect(area);
  assertEquals(0,area.left,.1f);assertEquals(-90,area.top,.1f);
  image.requestLayout();assertTrue(cell.isLayoutRequested());
  layout(cell,270,270);
  assertEquals(270,image.getWidth());
  image.setAdjustViewBounds(true);layout(cell,270,270);
  image.arrived(landscape);
  assertTrue(cell.isLayoutRequested());
 }
 @Test public void wrapIsNotFixed(){
  FrameLayout group=new FrameLayout(RuntimeEnvironment.getApplication());
  Motion.PreviewImage image=new Motion.PreviewImage(group.getContext());
  group.addView(image,-2,-2);layout(group,360,360);
  image.arrived(Bitmap.createBitmap(96,80,Bitmap.Config.ARGB_8888));
  assertTrue(group.isLayoutRequested());
  layout(group,360,360);
  assertEquals(image.getDrawable().getIntrinsicWidth(),image.getWidth());
  assertEquals(image.getDrawable().getIntrinsicHeight(),image.getHeight());
 }
}
