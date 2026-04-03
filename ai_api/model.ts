import { t, type Static } from "elysia";
import { z } from "zod";

// --- Zod Schema (大模型输出约束) ---

export const tocEntryZod = z.object({
  level: z.number().int().describe("标题层级。例如第一级大章为 1，1.2 节为 2，1.2.3 为 3"),
  chapterNumber: z.string().nullable().describe("章节编号纯文本，如 '1', '1.2', '第五章'。如果没有编号则为 null"),
  title: z.string().describe("章节的纯文本标题，不要包含点号（......）或页码"),
  logicalPage: z.number().int().describe("目录上标注的页码数字"),
});

export const tocAnalyzeZod = z.object({
  isTocPage: z.boolean().describe("当前图片的内容是否为目录页 (Table of Contents)？"),
  continueNext: z.boolean().describe("根据页面底部特征判断，目录是否未完结，需要继续读取下一页图片？如果到底了请填 false。"),
  entries: z.array(tocEntryZod).describe("提取到的目录项列表。如果不是目录页，必须返回空数组 []。"),
});

export const pageNumberAnalyzeZod = z.object({
  logicalPage: z.number().int().nullable().describe("图片页眉或页脚标注的逻辑页码（纯数字）。如果是封面或没有标注页码，请返回 null。")
});

export type TocAnalyzeZodType = z.infer<typeof tocAnalyzeZod>;
export type PageNumberAnalyzeZodType = z.infer<typeof pageNumberAnalyzeZod>;

// --- Elysia Schema (API 接口进出参约束) ---

// Rust 传给 Node.js 的请求体（复用，只需传 base64 图片即可）
export const imagePostBody = t.Object({
  imageBase64: t.String({ description: "纯 Base64 字符串（不包含 data:image/png;base64, 前缀）" }),
});

export type ImagePostBodyType = Static<typeof imagePostBody>;

// TOC 接口的返回格式
export const tocAnalyzeResponseSchema = t.Object({
  isTocPage: t.Boolean(),
  continueNext: t.Boolean(),
  entries: t.Array(
    t.Object({
      level: t.Integer(),
      chapterNumber: t.Union([t.String(), t.Null()]),
      title: t.String(),
      logicalPage: t.Integer(),
    })
  ),
});

// 页码提取接口的返回格式
export const pageNumberResponseSchema = t.Object({
  logicalPage: t.Union([t.Integer(), t.Null()]),
});