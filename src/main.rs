use std::{net::SocketAddr, path::PathBuf, process::ExitCode};

use clap::{Args, Parser, Subcommand, error::ErrorKind};
use tracing::{error, info, warn};
use xindex::api;

#[derive(Debug, Clone, Args)]
struct ServeArgs {
    /// 后端监听的主机和端口（默认：127.0.0.1:6543）
    #[arg(
        short = 'a',
        long,
        default_value = "127.0.0.1:6543",
        hide_default_value = true,
        value_name = "主机:端口"
    )]
    addr: SocketAddr,

    /// 插件可执行文件或插件目录（可重复；默认扫描宿主所在目录里的 xindex-plugin-*）
    #[arg(short = 'P', long = "plugin", value_name = "路径")]
    plugin: Vec<PathBuf>,
}

#[derive(Debug, Parser)]
#[command(
    name = "xindex",
    version,
    about = "资料源管理后端服务",
    override_usage = "xindex [选项] [子命令]",
    disable_help_flag = true,
    disable_version_flag = true,
    help_template = "{about-with-newline}\n用法：{usage}\n\n选项：\n{options}\n\n子命令：\n{subcommands}"
)]
struct Cli {
    #[command(flatten)]
    serve: ServeArgs,

    /// SQLite 资料库文件路径（默认：当前目录下的 index.db）
    #[arg(short = 'd', long, global = true, value_name = "文件")]
    database: Option<PathBuf>,

    /// 子命令（省略则启动后端 HTTP 服务）
    #[command(subcommand)]
    command: Option<CliCommand>,

    /// 显示帮助信息
    #[arg(short = 'h', long, action = clap::ArgAction::Help)]
    help: Option<bool>,

    /// 显示版本信息
    #[arg(short = 'V', long, action = clap::ArgAction::Version)]
    version: Option<bool>,
}

#[derive(Debug, Subcommand)]
enum CliCommand {
    /// 启动后端 HTTP 服务（省略子命令时的默认行为）
    Serve(ServeArgs),
    /// 导出静态日历站点所需的按年 JSON 数据
    ExportStatic {
        /// 输出目录（默认：当前目录下的 static-data）
        #[arg(short = 'o', long, default_value = "static-data", value_name = "目录")]
        output: PathBuf,
    },
}

fn parse_cli() -> Result<Cli, ExitCode> {
    match Cli::try_parse() {
        Ok(cli) => Ok(cli),
        Err(error) if matches!(error.kind(), ErrorKind::DisplayHelp | ErrorKind::DisplayVersion) => {
            if let Err(write_error) = error.print() {
                error!("无法输出命令行信息：{write_error}");
                return Err(ExitCode::FAILURE);
            }
            Err(ExitCode::SUCCESS)
        }
        Err(error) => {
            let message = match error.kind() {
                ErrorKind::UnknownArgument => "命令行中包含未知参数",
                ErrorKind::InvalidValue | ErrorKind::ValueValidation => "命令行参数值无效",
                ErrorKind::ArgumentConflict => "命令行参数相互冲突",
                ErrorKind::MissingRequiredArgument => "缺少必需的命令行参数",
                ErrorKind::TooFewValues | ErrorKind::TooManyValues | ErrorKind::WrongNumberOfValues => {
                    "命令行参数值数量不正确"
                }
                _ => "命令行参数无效",
            };
            error!("{message}，请使用 -h 或 --help 查看用法");
            Err(ExitCode::FAILURE)
        }
    }
}

#[tokio::main]
async fn main() -> ExitCode {
    tracing_subscriber::fmt()
        .with_target(false)
        .compact()
        .init();

    let cli = match parse_cli() {
        Ok(cli) => cli,
        Err(exit_code) => return exit_code,
    };

    match run(cli).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            error!("{message}");
            ExitCode::FAILURE
        }
    }
}

async fn run(cli: Cli) -> Result<(), String> {
    let database = match cli.database {
        Some(path) => path,
        None => std::env::current_dir()
            .map_err(|error| format!("无法获取当前目录：{error}"))?
            .join(xindex::repository::DEFAULT_DATABASE_FILE),
    };
    let repository = xindex::repository::LibraryRepository::new(database.clone());
    repository
        .open()
        .map_err(|error| format!("无法初始化资料库 {}：{error}", database.display()))?;

    let serve = match cli.command {
        Some(CliCommand::ExportStatic { output }) => {
            let report = repository
                .export_static(&output)
                .map_err(|error| format!("导出静态数据失败：{error}"))?;
            info!(
                "已导出静态日历数据至 {}：共 {} 条记录，覆盖 {} 个年份（{} ~ {}），另有 {} 条无日期记录",
                output.display(),
                report.total_items,
                report.total_years,
                report.min_date.as_deref().unwrap_or("-"),
                report.max_date.as_deref().unwrap_or("-"),
                report.undated_total
            );
            return Ok(());
        }
        Some(CliCommand::Serve(args)) => args,
        None => cli.serve,
    };

    let listener = tokio::net::TcpListener::bind(serve.addr)
        .await
        .map_err(|error| format!("无法监听地址 {}：{error}", serve.addr))?;

    info!(
        "后端服务已启动：访问地址 http://{}，资料库文件 {}",
        serve.addr,
        database.display()
    );
    axum::serve(listener, api::router(database, serve.plugin))
        .with_graceful_shutdown(shutdown_signal())
        .await
        .map_err(|error| format!("后端服务异常退出：{error}"))
}

async fn shutdown_signal() {
    match tokio::signal::ctrl_c().await {
        Ok(()) => info!("收到终止信号，正在关闭后端服务"),
        Err(error) => warn!("无法监听终止信号：{error}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_line_defaults_are_stable() {
        let cli = Cli::try_parse_from(["xindex"]).unwrap();

        assert_eq!(cli.serve.addr, "127.0.0.1:6543".parse().unwrap());
        assert_eq!(cli.database, None);
    }

    #[test]
    fn command_line_accepts_short_and_long_options() {
        let short = Cli::try_parse_from(["xindex", "-a", "127.0.0.1:7000", "-d", "/tmp/short.sqlite3"]).unwrap();
        let long =
            Cli::try_parse_from(["xindex", "--addr", "127.0.0.1:8000", "--database", "/tmp/long.sqlite3"]).unwrap();

        assert_eq!(short.serve.addr, "127.0.0.1:7000".parse().unwrap());
        assert_eq!(short.database, Some(PathBuf::from("/tmp/short.sqlite3")));
        assert_eq!(long.serve.addr, "127.0.0.1:8000".parse().unwrap());
        assert_eq!(long.database, Some(PathBuf::from("/tmp/long.sqlite3")));
    }

    #[test]
    fn serve_subcommand_parses_addr_database_and_plugins() {
        let cli = Cli::try_parse_from([
            "xindex",
            "serve",
            "-a",
            "127.0.0.1:8001",
            "-d",
            "/tmp/serve.db",
            "-P",
            "/tmp/plugins",
        ])
        .unwrap();
        assert_eq!(cli.database, Some(PathBuf::from("/tmp/serve.db")));
        match cli.command {
            Some(CliCommand::Serve(args)) => {
                assert_eq!(args.addr, "127.0.0.1:8001".parse().unwrap());
                assert_eq!(args.plugin, vec![PathBuf::from("/tmp/plugins")]);
            }
            other => panic!("应解析出 serve 子命令，实际为 {other:?}"),
        }
    }

    #[test]
    fn export_static_subcommand_parses_database_and_output() {
        let cli = Cli::try_parse_from(["xindex", "export-static", "-d", "/tmp/lib.db", "-o", "/tmp/out-data"]).unwrap();
        assert_eq!(cli.database, Some(PathBuf::from("/tmp/lib.db")));
        match cli.command {
            Some(CliCommand::ExportStatic { output }) => {
                assert_eq!(output, PathBuf::from("/tmp/out-data"));
            }
            other => panic!("应解析出 export-static 子命令，实际为 {other:?}"),
        }
    }
}
