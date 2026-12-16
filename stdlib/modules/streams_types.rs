// SPDX-License-Identifier: GPL-3.0-only
pub use rv_Reader as Reader;
pub use rv_Writer as Writer;
pub type Input = rv_Input;
pub type Output = rv_Output;
pub type Memory = rv_Memory;
pub type Sink = rv_Sink;
pub type BufferedReader<R> = rv_BufferedReader<R>;
pub type BufferedWriter<W> = rv_BufferedWriter<W>;
pub type Transfer<R, W> = rv_Transfer<R, W>;
