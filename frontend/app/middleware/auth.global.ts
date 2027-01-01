export default defineNuxtRouteMiddleware(async (to) => {
  const auth = useAuthSession()
  const session = await auth.load()
  if (to.path === '/') {
    return navigateTo(session ? '/projects' : '/login')
  }
  if (!session && to.path !== '/login') {
    return navigateTo({
      path: '/login',
      query: to.fullPath && to.fullPath !== '/' ? { returnTo: to.fullPath } : undefined
    })
  }
  if (session && to.path === '/login') {
    return navigateTo('/projects')
  }
})
