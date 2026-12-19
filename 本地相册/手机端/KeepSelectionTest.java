package org.shiguang.album;
import java.util.*;
public class KeepSelectionTest {
 static void expect(boolean ok){if(!ok)throw new AssertionError();}
 public static void main(String[] args){
  KeepSelection s=new KeepSelection();
  Set<String> saved=new HashSet<>(Arrays.asList("doc","video"));
  List<String> visible=Arrays.asList("doc","city","video","forest");
  s.toggle("city");expect(!s.active&&s.count()==0);
  s.begin();s.toggle("doc");s.toggle("city");
  expect(s.changes(saved,true).equals(Arrays.asList("city")));
  expect(s.changes(saved,false).equals(Arrays.asList("doc")));
  s.toggle("doc");expect(s.count()==1&&!s.has("doc"));
  s.all(visible);expect(s.count()==4);
  expect(s.changes(saved,false).equals(Arrays.asList("doc","video")));
  expect(s.changes(saved,true).equals(Arrays.asList("city","forest")));
  s.all(visible);expect(s.count()==0);
  s.all(Arrays.asList("forest","city"));expect(!s.has("video"));
  saved.addAll(s.changes(saved,true));expect(saved.size()==4);
  s.end();expect(!s.active&&s.changes(saved,false).isEmpty());
  s.begin();s.all(Arrays.asList("doc","video"));saved.removeAll(s.changes(saved,false));
  expect(saved.equals(new HashSet<>(Arrays.asList("city","forest"))));
  List<String> many=new ArrayList<>();for(int i=0;i<5319;i++)many.add("key"+i);
  s.all(many);expect(s.count()==5319&&s.changes(saved,true).size()==5319);
  s.end();expect(s.count()==0);System.out.println("OK: mixed, filtered, select all, clear, add, remove, cancel, 5319 entries");
 }
}
