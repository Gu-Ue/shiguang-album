package org.shiguang.album;

import java.time.LocalDate;
import java.util.ArrayList;
import java.util.Locale;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

final class AlbumQuery {
 private static final Pattern DATE=Pattern.compile("(\\d{4})年(?:(\\d{1,2})月(?:(\\d{1,2})[日号]?)?)?");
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
  for(String word:query.trim().toLowerCase(Locale.ROOT).split("\\s+")){
   if(word.isEmpty())continue;
   if(word.equals("往年今日")||word.equals("那年今日")){anniversary=true;continue;}
   if(word.equals("今天")){prefixes.add(today);continue;}
   if(word.equals("昨天")){prefixes.add(now.minusDays(1).toString());continue;}
   if(word.equals("近7天")||word.equals("近30天")){
    between(now.minusDays(word.equals("近7天")?6:29).toString(),today);continue;
   }
   if(word.length()==22&&word.startsWith("..",10)){
    try{
     LocalDate first=LocalDate.parse(word.substring(0,10)),last=LocalDate.parse(word.substring(12));
     if(first.getYear()>0&&!first.isAfter(last)){between(first.toString(),last.toString());continue;}
    }catch(java.time.format.DateTimeParseException ignored){}
   }
   Matcher m=DATE.matcher(word);
   if(!m.matches()){words.add(word);continue;}
   String date=m.group(1);
   for(int i=2;i<=3&&m.group(i)!=null;i++)date+="-"+(m.group(i).length()==1?"0":"")+m.group(i);
   prefixes.add(date);
  }
 }
 boolean dateMatches(String date){
  if(!end.isEmpty()&&(date.length()<10||date.compareTo(start)<0||date.substring(0,10).compareTo(end)>0))return false;
  if(anniversary&&(date.length()<10||date.compareTo(today)>=0||!date.regionMatches(4,today,4,6)))return false;
  for(String prefix:prefixes)if(!date.startsWith(prefix))return false;
  return true;
 }
 boolean hasWords(){return !words.isEmpty();}
 boolean matches(String index){
  for(String word:words)if(!index.contains(word))return false;
  return true;
 }
}
