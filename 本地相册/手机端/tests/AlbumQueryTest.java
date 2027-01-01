package org.shiguang.album;
import static org.junit.Assert.*;
import java.time.LocalDate;
import org.junit.Test;

public class AlbumQueryTest {
 private AlbumQuery parse(String s){return new AlbumQuery(s,LocalDate.of(2026,12,29));}
 private boolean matches(String q){
  AlbumQuery a=parse(q);
  return a.dateMatches("2024-02-09 18:30:00")&&a.matches("海边.jpg");
 }
 @Test public void flexibleCalendar(){
  for(String q:new String[]{"2024-2-9","2024.2.09","2024/02/9","20240209","2024年2月9号","2024 年 2 月 9 日","2024 / 02 / 09","202402","2024年2月","2月9日","02-09","2/9","2024.2.3 至 2024/2/9","20240209..20240212","2024-2-9 海边"})
   assertTrue(q,matches(q));
  for(String q:new String[]{"2024-2-8","2024-2-29","2月8日","2024/2/10~2024/2/11","20240230","2024/2/30"})assertFalse(q,matches(q));
  assertTrue(parse("2024年2月29日").dateMatches("2024-02-29"));
 }
 @Test public void filenamesAreNotDates(){
  for(String q:new String[]{"IMG_20240209.jpg","123","20240209.png","旅行2024","2024年会"})assertTrue(q,parse(q).hasWords());
  assertFalse(matches("2024-02-09 上海"));
 }
}
