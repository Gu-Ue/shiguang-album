package org.shiguang.album;
import android.view.View;
import java.util.ArrayList;
import java.util.concurrent.TimeUnit;
import org.junit.Test;
import org.junit.runner.RunWith;
import org.robolectric.Robolectric;
import org.robolectric.RobolectricTestRunner;
import org.robolectric.annotation.Config;
import org.robolectric.annotation.LooperMode;
import static org.junit.Assert.*;

@RunWith(RobolectricTestRunner.class)
@Config(sdk=33,manifest=Config.NONE,qualifiers="w320dp-h550dp-mdpi")
@LooperMode(LooperMode.Mode.PAUSED)
public class AssistantUiTest {
 void offline(int width,float scale) throws Exception {
  Main m=Robolectric.buildActivity(Main.class).create().get();
  m.jobs.submit(()->{}).get(5,TimeUnit.SECONDS);
  m.online=false;
  boolean hasEntry=false;
  for(int i=0;i<m.selectionTop.getChildCount();i++){
   View item=m.selectionTop.getChildAt(i);
   if(item instanceof android.widget.TextView&&"AI 选片".contentEquals(((android.widget.TextView)item).getText()))hasEntry=true;
  }
  assertTrue(hasEntry);
  AlbumAssistant a=new AlbumAssistant(m,"all",new ArrayList<>());
  a.show();
  a.input.setText("海边的日落");
  a.input.setTextSize(16*scale);
  a.body.measure(View.MeasureSpec.makeMeasureSpec(width,View.MeasureSpec.EXACTLY),View.MeasureSpec.makeMeasureSpec(550,View.MeasureSpec.EXACTLY));
  a.body.layout(0,0,width,550);
  assertTrue(a.send.getWidth()>46);
  assertTrue(a.scroller.getHeight()>40);
  assertTrue(a.status.getText().toString().contains("未连接"));
  a.send.performClick();
  assertFalse(a.busy);
  assertEquals(HomeSwipe.AI,m.deck.slot);
  assertEquals("AI",m.destination(HomeSwipe.AI).getContentDescription());
  assertSame(a.body,m.deck.pages[HomeSwipe.AI]);
  m.destination(1).performClick();m.destination(HomeSwipe.AI).performClick();
  assertSame(a,m.deck.assistant);
  assertEquals("海边的日落",a.input.getText().toString());
  assertEquals("推荐第 2 张",AlbumAssistant.formatted("推荐**第 2 张**").toString());
  m.deck.open(0);
  AlbumAssistant b=new AlbumAssistant(m,"all",new ArrayList<>());
  assertEquals("海边的日落",b.input.getText().toString());
  assertEquals("",new AlbumAssistant(m,"album",new ArrayList<>()).input.getText().toString());
  b.show();b.connect();assertEquals(0,b.sequence);m.deck.open(0);
 }
 @Test public void small()throws Exception{offline(320,1.3f);}
 @Test @Config(qualifiers="w360dp-h640dp-night-mdpi") public void dark()throws Exception{offline(360,1);}
 @Test @Config(qualifiers="w412dp-h860dp-mdpi") public void large()throws Exception{offline(412,1.5f);}
}
