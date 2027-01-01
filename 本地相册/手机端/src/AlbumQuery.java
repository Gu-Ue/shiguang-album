package org.shiguang.album;

import java.time.LocalDate;
import java.util.ArrayList;
import java.util.Locale;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

final class AlbumQuery {
 // Keep dates separate from filenames. Parse once per query, not once per photo.
 private static final Pattern YEAR=Pattern.compile("(\\d{4})(?:[-/.](\\d{1,2})(?:[-/.](\\d{1,2}))?)?");
 private static final Pattern ANNUAL=Pattern.compile("(\\d{1,2})[-/](\\d{1,2})");
 private static final Pattern COMPACT=Pattern.compile("[0-9]{6}(?:[0-9]{2})?");
 private static final Pattern CHINESE=Pattern.compile("(?:(\\d{4})年)?(\\d{1,2})月(?:(\\d{1,2})[日号]?)?");
 private static final Pattern RANGE=Pattern.compile("\\.\\.|[到至~～]");
 private static final Pattern SPACES=Pattern.compile("(?<=[0-9])\\s+(?=[年月日号./至到~～-])|(?<=[年月日号./至到~～-])\\s+(?=[0-9])");
 static String calendarKey(String word){
  if(word.isEmpty()||!Character.isDigit(word.charAt(0)))return null;
  if(COMPACT.matcher(word).matches())
   word=word.substring(0,4)+"-"+word.substring(4,6)+(word.length()==8?"-"+word.substring(6):"");
  if(word.length()==5&&word.endsWith("年"))word=word.substring(0,4);
  Matcher m=YEAR.matcher(word);
  if(!m.matches())m=CHINESE.matcher(word);
  boolean annual=!m.matches();
  if(annual){
   m=ANNUAL.matcher(word);
   if(!m.matches())return null;
  }
  String year=annual?null:m.group(1),month=m.group(annual?1:2),day=m.group(annual?2:3);
  try{
   int y=year==null?2000:Integer.parseInt(year);
   if(y==0)return null;
   String iso=LocalDate.of(y,month==null?1:Integer.parseInt(month),day==null?1:Integer.parseInt(day)).toString();
   return iso.substring(year==null?4:0,day!=null?10:month!=null?7:4);
  }catch(java.time.DateTimeException e){return null;}
 }
 private final String today;
 private final ArrayList<String> prefixes=new ArrayList<>(), words=new ArrayList<>();
 private boolean anniversary;
 boolean memory(){return anniversary;}
 private String start="",end="";
 static String toggleTime(String query,String word){
  ArrayList<String> keep=new ArrayList<>();
  boolean removing=false;
  for(String part:query.trim().split("\\s+")){
   if(part.isEmpty())continue;
   if(part.equals(word)){removing=true;continue;}
   if(part.equals("今天")||part.equals("昨天")||part.equals("往年今日")||part.equals("那年今日")
      ||part.equals("近7天")||part.equals("近30天"))continue;
   keep.add(part);
  }
  if(!removing)keep.add(word);
  return String.join(" ",keep);
 }
 private void between(String from,String until){
  if(start.compareTo(from)<0)start=from;
  if(end.isEmpty()||end.compareTo(until)>0)end=until;
 }

 AlbumQuery(String query,LocalDate now){
  today=now.toString();
  String compact=SPACES.matcher(query.trim()).replaceAll("");
  for(String word:compact.toLowerCase(Locale.ROOT).split("\\s+")){
   if(word.isEmpty())continue;
   if(word.equals("往年今日")||word.equals("那年今日")){anniversary=true;continue;}
   if(word.equals("今天")){prefixes.add(today);continue;}
   if(word.equals("昨天")){prefixes.add(now.minusDays(1).toString());continue;}
   if(word.equals("近7天")||word.equals("近30天")){
    between(now.minusDays(word.equals("近7天")?6:29).toString(),today);continue;
   }
   String[] interval=RANGE.split(word,2);
   if(interval.length==2){
    String a=calendarKey(interval[0]),b=calendarKey(interval[1]);
    if(a!=null&&b!=null&&a.length()==10&&b.length()==10&&a.compareTo(b)<=0){
     between(a,b);continue;
    }
   }
   String key=calendarKey(word);
   if(key==null)words.add(word);else prefixes.add(key);
  }
 }
 boolean dateMatches(String date){
  if(!end.isEmpty()&&(date.length()<10||date.compareTo(start)<0||date.substring(0,10).compareTo(end)>0))return false;
  if(anniversary&&(date.length()<10||date.compareTo(today)>=0||!date.regionMatches(4,today,4,6)))return false;
  for(String prefix:prefixes)if(!date.startsWith(prefix,prefix.startsWith("-")?4:0))return false;
  return true;
 }
 boolean hasWords(){return !words.isEmpty();}
 boolean matches(String index){
  for(String word:words)if(!index.contains(word))return false;
  return true;
 }
}
