import {
  SelfHostingPage,
  selfHostingMetadata,
} from "@/components/docs/self-hosting-page"

export const generateMetadata = () => selfHostingMetadata("operate")

export default function Page() {
  return <SelfHostingPage page="operate" />
}
