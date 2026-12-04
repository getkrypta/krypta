import {
  SelfHostingPage,
  selfHostingMetadata,
} from "@/components/docs/self-hosting-page"

export const generateMetadata = () => selfHostingMetadata("start")

export default function Page() {
  return <SelfHostingPage page="start" />
}
