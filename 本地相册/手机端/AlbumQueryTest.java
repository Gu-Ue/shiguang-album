package org.shiguang.album;

import java.time.LocalDate;
public class AlbumQueryTest {
 static void check(boolean ok){if(!ok)throw new AssertionError();}
 public static void main(String[] args){
  LocalDate day=LocalDate.of(2024,3,1);
  AlbumQuery q=new AlbumQuery("往年今日 厦门 视频",day);
  check(q.dateMatches("2020-03-01 00:00:00"));check(!q.dateMatches("2024-03-01 09:02:10"));
  check(!q.dateMatches("2023-03-11 09:02:10"));check(!q.dateMatches("2025-03-01 09:02:10"));
  check(q.matches("福建厦门 视频 camera"));check(!q.matches("福建厦门 照片"));
  check(new AlbumQuery("昨天",day).dateMatches("2024-02-29"));
  check(new AlbumQuery("2020年3月1日",day).dateMatches("2020-03-01"));
  check(new AlbumQuery("2020年3月",day).dateMatches("2020-03-10"));
  check(new AlbumQuery("今天",day).dateMatches("2024-03-01"));
  check(AlbumQuery.toggleTime("湖 昨天 照片","近7天").equals("湖 照片 近7天"));
  check(AlbumQuery.toggleTime("湖 近7天","近7天").equals("湖"));
  check(new AlbumQuery("近7天",day).dateMatches("2024-02-24"));
  check(!new AlbumQuery("近7天",day).dateMatches("2024-02-23"));
  check(!new AlbumQuery("近30天",day).dateMatches("2024-03-02"));
  check(new AlbumQuery("2024-02-29..2024-03-01",day).dateMatches("2024-03-01 23:00:00"));
  check(!new AlbumQuery("2024-02-29..2024-03-01",day).dateMatches("2024-03-02"));
  check(new AlbumQuery("2024-02-30..2024-03-01",day).hasWords());
  System.out.println("AlbumQuery passed");
 }
}
