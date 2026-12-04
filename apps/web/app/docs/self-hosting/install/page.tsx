import {
  SelfHostingPage,
  selfHostingMetadata,
} from "@/components/docs/self-hosting-page"

export const generateMetadata = () => selfHostingMetadata("install")

export default function Page() {
  return <SelfHostingPage page="install" />
}
