import { defineStore } from "pinia";
import { overviewLoad, toBookError, type BookError, type OverviewData } from "../lib/api";

export const useOverviewStore = defineStore("overview", {
  state: () => ({
    data: null as OverviewData | null,
    loading: false,
    error: null as BookError | null,
  }),
  actions: {
    async load(): Promise<void> {
      this.loading = true;
      this.error = null;
      try {
        this.data = await overviewLoad();
      } catch (error) {
        this.error = toBookError(error);
      } finally {
        this.loading = false;
      }
    },
  },
});
