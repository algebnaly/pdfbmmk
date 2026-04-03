import { google } from "@ai-sdk/google";
import { generateText, Output } from "ai";
import {
  tocAnalyzeZod,
  pageNumberAnalyzeZod,
  type TocAnalyzeZodType,
  type PageNumberAnalyzeZodType,
} from "./model";

const model = google("gemini-3-flash-preview");

export async function analyzeTocImage(
  imageBase64: string,
): Promise<TocAnalyzeZodType> {
  console.log("Analyzing TOC image...");
  // 将 base64 字符串转换为 Buffer 供 SDK 稳定调用
  const imageBuffer = Buffer.from(imageBase64, "base64");

  const result = await generateText({
    model,
    output: Output.object({
      schema: tocAnalyzeZod,
    }),
    messages: [
      {
        role: "user",
        content: [
          {
            type: "text",
            text: `你是一个专业的 PDF 视觉解析引擎。请分析这张文档图片：
1. 判断这是否是目录页 (Table of Contents)。
2. 如果是，观察页面底部内容，判断目录是否还在继续（如列表被突然截断）。
3. 提取所有的目录条目，包含层级、编号、标题和逻辑页码。严格忽略由于排版产生的对齐点号（...）。`,
          },
          { type: "image", image: imageBuffer },
        ],
      },
    ],
  });

  console.log(
    `TOC Analysis Complete: isToc=${result.output.isTocPage}, continueNext=${result.output.continueNext}, entries=${result.output.entries.length}`,
  );
  return result.output;
}

export async function extractPageNumberImage(
  imageBase64: string,
): Promise<PageNumberAnalyzeZodType> {
  console.log("Extracting logical page number from image...");
  const imageBuffer = Buffer.from(imageBase64, "base64");

  const result = await generateText({
    model,
    output: Output.object({ schema: pageNumberAnalyzeZod }),
    messages: [
      {
        role: "user",
        content: [
          {
            type: "text",
            text: `你是一个专业的视觉引擎。请观察这张图片的顶部（页眉）和底部（页脚）边缘区域。
找出代表当前页面的“逻辑页码”（通常是独立的阿拉伯数字或罗马数字）。
不要提取正文中的数字，只关注作为页码标记的数字。如果没找到，直接返回 null。`,
          },
          { type: "image", image: imageBuffer },
        ],
      },
    ],
  });

  console.log(`Logical Page Extracted: ${result.output.logicalPage}`);
  return result.output;
}
