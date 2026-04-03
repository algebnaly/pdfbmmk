import { Elysia } from "elysia";
import { 
  imagePostBody, 
  tocAnalyzeResponseSchema, 
  pageNumberResponseSchema 
} from "./model";
import { analyzeTocImage, extractPageNumberImage } from "./llm_backend";

const app = new Elysia()
  // 1. 识别并提取目录页
  .post("/analyzeToc", async ({ body }) => {
    return await analyzeTocImage(body.imageBase64);
  }, {
    body: imagePostBody,
    response: tocAnalyzeResponseSchema
  })
  
  // 2. 提取正文页的逻辑页码
  .post("/extractPageNumber", async ({ body }) => {
    return await extractPageNumberImage(body.imageBase64);
  }, {
    body: imagePostBody,
    response: pageNumberResponseSchema
  })
  
  .listen(6000);

console.log(
  `🦊 Multimodal PDF Analyzer is running at ${app.server?.hostname}:${app.server?.port}`
);