import { expect, it } from "vitest";
import { validateAccount } from "../components/Providers";

const local = {id:"test", name:"Local", apiKey:"", modelSpec:"openai-compatible:qwen:7b",baseUrl:"http://localhost:8000/v1"};
it("allows local servers and HTTPS custom endpoints",()=>{
  expect(validateAccount(local)).toBe("");
  expect(validateAccount({...local,baseUrl:"https://example.org/v1"})).toBe("");
});
it("rejects invalid routes before testing or saving credentials",()=>{
  for(const baseUrl of ["http://example.org","https://name:pw@example.org","https://example.org/?token=x","not a url"]){
    expect(validateAccount({...local,baseUrl})).toBeTruthy();
  }
  expect(validateAccount({...local,modelSpec:"openai-compatible:"})).toBeTruthy();
  expect(validateAccount({...local,modelSpec:"gemini:model"})).toBeTruthy();
});
